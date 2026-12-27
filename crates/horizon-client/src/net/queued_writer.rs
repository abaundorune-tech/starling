//! One bounded writer owner. Receiving callbacks never block their own receive loop
//! while a large reply waits for the peer to drain its socket or memory pipe.
use horizon_mod_runtime::byte_channel::{self, Permit, ReserveError, Sender, TrySendError};
use horizon_protocol::payload_negotiation::Phase;
use horizon_protocol::{
    Error, Result,
    adapter::ServerVersion,
    connection::{Closer, ConnWriter, Framing},
    frame::FrameSize,
};
use mod_api::{PayloadFrameStage, PayloadId, PayloadSendError, SendPacketError};
use std::sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicBool, Ordering},
};

use std::thread::JoinHandle;

const CAPACITY: usize = 16 * 1024 * 1024;
// Covers the pending transaction journal record as well as the queue's own node.
const PUBLICATION_OVERHEAD: usize = 512;

fn inspect_verification(
    verification: &super::verification_queue::VerificationControl,
    generation: u64,
    phase: Phase,
    body: &[u8],
    prepared: bool,
    gate: bool,
) -> Result<bool> {
    use super::verification_queue::Disposition;
    let state = match phase {
        Phase::Configuration => horizon_protocol::State::Configuration,
        Phase::Play => horizon_protocol::State::Play,
    };
    let id = horizon_protocol::buf::Reader::new(body).varint()?;
    let decision = verification.queue.lock().unwrap().inspect(
        generation,
        state,
        id,
        body,
        prepared,
        gate,
        verification.gate_movement,
        verification.record_history,
    );
    match decision {
        Disposition::Pass => Ok(true),
        Disposition::Held(_) => Ok(false),
        Disposition::Refused => Err(Error::new("outbound verification queue is full")),
    }
}

enum WriteJob {
    Packet(Vec<u8>),
    Contents(Vec<u8>),
    InspectedContents {
        body: Vec<u8>,
        contents: Vec<u8>,
    },
    Approved {
        body: Vec<u8>,
        prepared: bool,
    },
    Transition {
        body: Vec<u8>,
        phase: Phase,
        generation: u64,
    },
    Disconnect(Vec<u8>),
}

#[derive(Clone)]
pub(crate) struct QueuedWriter(Arc<Inner>);
pub(crate) struct Inner {
    #[cfg(any(test, feature = "test-payload-probe"))]
    // attempts, successful send returns, active input bytes, active calls.
    // ConnWriter::send_contents returns after write_all; it does not flush.
    probe: Arc<[std::sync::atomic::AtomicUsize; 4]>,
    sender: Mutex<Option<Sender<WriteJob>>>,
    worker: Mutex<Option<JoinHandle<ConnWriter>>>,
    framing: Framing,
    // The worker owns the writer for its lifetime; its interceptor cannot change
    // while this queue is active. Preserve raw bodies only when it needs them.
    inspect_prepared: bool,
    closer: Arc<Closer>,
    verification: Option<Arc<super::verification_queue::VerificationControl>>,
    alive: Arc<AtomicBool>,
    retired: AtomicBool,
    terminal: AtomicBool,
    version: ServerVersion,
    secure_chat: Box<dyn Fn() -> Option<bool> + Send + Sync>,
    phase: Mutex<(u64, Phase)>,
}
impl std::ops::Deref for QueuedWriter {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

/// Prepared once, charged immediately, invisible to the writer until root commit.
pub struct PreparedPayload {
    permit: Permit<WriteJob>,
    job: WriteJob,
    alive: Arc<AtomicBool>,
}
impl PreparedPayload {
    pub fn publish(self) -> std::result::Result<(), PayloadSendError> {
        if !self.alive.load(Ordering::Acquire) {
            return Err(PayloadSendError::Disconnected);
        }
        self.permit
            .publish(self.job)
            .map_err(|_| PayloadSendError::Disconnected)
    }
}
enum PrepareFailure {
    Closed,
    Full,
    Encode(Error),
}
/// An exact physical writer and protocol incarnation, never a Play/CFG boolean.
pub struct PreparedPacket {
    writer: Weak<Inner>,
    generation: u64,
    payload: PreparedPayload,
}
impl PreparedPacket {
    pub fn publish(self) {
        let Some(writer) = self.writer.upgrade() else {
            return;
        };
        let phase = writer.phase.lock().unwrap();
        if phase.0 == self.generation && phase.1 == Phase::Play {
            let _ = self.payload.publish();
        }
    }
}
impl QueuedWriter {
    #[cfg(any(test, feature = "test-payload-probe"))]
    pub(crate) fn diagnostics(&self) -> String {
        let stats = match self.sender.try_lock() {
            Ok(sender) => sender.as_ref().map(|s| s.stats()),
            Err(_) => return "writer sender busy/poisoned".into(),
        };
        let window = stats.map(|s| CAPACITY.saturating_sub(s.reserved_bytes));
        format!(
            "writer window={window:?} capacity={CAPACITY} alive={} terminal={} retired={} stats={stats:?} send_attempts={} send_ok={} active_send_input_bytes={} active_sends={} flush_count=unavailable(no flush call)",
            self.alive.load(Ordering::Acquire),
            self.terminal.load(Ordering::Acquire),
            self.retired.load(Ordering::Acquire),
            self.probe[0].load(Ordering::Relaxed),
            self.probe[1].load(Ordering::Relaxed),
            self.probe[2].load(Ordering::Relaxed),
            self.probe[3].load(Ordering::Relaxed)
        )
    }
    /// Queue the ACK and change incarnation under the generic-publication gate.
    /// Raw publication uses its separate epoch gate; this never acquires it.
    pub(crate) fn transition_protocol(&self, protocol: Phase, ack: &[u8]) -> Result<()> {
        let mut phase = self.phase.lock().unwrap();
        let generation = phase
            .0
            .checked_add(1)
            .ok_or_else(|| Error::new("network phase incarnation exhausted"))?;
        if !self.alive.load(Ordering::Acquire) {
            return Err(Error::new("client writer disconnected"));
        }
        let body = ack.to_vec();
        let capacity = body.capacity();
        let sender = self.sender.lock().unwrap();
        let queue = sender
            .as_ref()
            .ok_or_else(|| Error::new("writer retired"))?;
        match queue.try_send(
            WriteJob::Transition {
                body,
                phase: protocol,
                generation,
            },
            capacity,
        ) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                self.alive.store(false, Ordering::Release);
                self.closer.close();
                return Err(Error::new("client writer backpressure"));
            }
            Err(TrySendError::Disconnected(_)) => {
                return Err(Error::new("client writer disconnected"));
            }
        }
        *phase = (generation, protocol);
        Ok(())
    }
    pub(crate) fn prepare_packet(
        &self,
        body: Vec<u8>,
    ) -> std::result::Result<PreparedPacket, SendPacketError> {
        let (generation, protocol) = *self.phase.lock().unwrap();
        if protocol != Phase::Play {
            return Err(SendPacketError::NotInPlay);
        }
        // Legacy adapters are stateful. Their FIFO worker must translate only
        // after root publication, with all preceding ACKs applied in order.
        let prepared = if self.version == ServerVersion::Current {
            self.prepare_contents(body)
        } else {
            self.prepare_job(WriteJob::Packet(body))
        };
        let payload = prepared.map_err(|error| match error {
            PrepareFailure::Closed => SendPacketError::NotConnected,
            PrepareFailure::Full => SendPacketError::Backpressure,
            PrepareFailure::Encode(error) => match error.frame_limit() {
                Some(detail) => SendPacketError::FrameTooLarge {
                    size: detail.size as u64,
                    limit: detail.limit as u64,
                },
                None => SendPacketError::EncodeFailed {
                    message: error.to_string(),
                },
            },
        })?;
        Ok(PreparedPacket {
            writer: Arc::downgrade(&self.0),
            generation,
            payload,
        })
    }
    pub(crate) fn new(writer: ConnWriter) -> Result<Self> {
        Self::new_with_verification(writer, None)
    }
    pub(crate) fn new_with_verification(
        writer: ConnWriter,
        verification: Option<Arc<super::verification_queue::VerificationControl>>,
    ) -> Result<Self> {
        Self::new_with_verification_phase(writer, verification, Phase::Configuration)
    }
    pub(crate) fn new_with_verification_phase(
        mut writer: ConnWriter,
        verification: Option<Arc<super::verification_queue::VerificationControl>>,
        initial_phase: Phase,
    ) -> Result<Self> {
        let framing = writer.framing();
        let inspect_prepared = writer.has_outbound_interceptor() || verification.is_some();
        let closer = Arc::new(writer.closer()?);
        let alive = Arc::new(AtomicBool::new(true));
        let version = writer.server_version();
        let secure_chat = Box::new(writer.legacy_secure_chat_observer());
        let (sender, receiver) = byte_channel::channel(CAPACITY).expect("nonzero writer capacity");
        #[cfg(any(test, feature = "test-payload-probe"))]
        let probe = Arc::new(std::array::from_fn::<_, 4, _>(|_| {
            std::sync::atomic::AtomicUsize::new(0)
        }));
        #[cfg(any(test, feature = "test-payload-probe"))]
        let writing = probe.clone();
        let running = alive.clone();
        let worker_verification = verification.clone();
        let worker = std::thread::Builder::new()
            .name("horizon-net-write".into())
            .spawn(move || {
                let verification = worker_verification;
                // The phase marker travels in the same FIFO as writes. Reading
                // the producer-side phase here would mislabel queued packets.
                let mut worker_phase = (0, initial_phase);
                while let Ok(job) = receiver.recv() {
                    let disconnect = matches!(&job, WriteJob::Disconnect(_));
                    #[cfg(any(test, feature = "test-payload-probe"))]
                    {
                        let bytes = match &job {
                            WriteJob::Packet(b)
                            | WriteJob::Contents(b)
                            | WriteJob::Disconnect(b) => b.len(),
                            WriteJob::InspectedContents { body, contents } => {
                                body.len().saturating_add(contents.len())
                            }
                            WriteJob::Approved { body, .. } | WriteJob::Transition { body, .. } => {
                                body.len()
                            }
                        };
                        writing[0].fetch_add(1, Ordering::Relaxed);
                        writing[2].store(bytes, Ordering::Relaxed);
                        writing[3].store(1, Ordering::Relaxed);
                    }
                    // The adapter may produce additional packets while translating a
                    // send. Install a per-job hook so their generation and phase are
                    // captured on the writer thread, not from a later producer state.
                    if let Some(gate) = &verification {
                        let gate = gate.clone();
                        let (generation, phase) = worker_phase;
                        let state = match phase {
                            Phase::Configuration => horizon_protocol::State::Configuration,
                            Phase::Play => horizon_protocol::State::Play,
                        };
                        let source = match &job {
                            WriteJob::Packet(body)
                            | WriteJob::Approved {
                                body,
                                prepared: false,
                            }
                            | WriteJob::Transition { body, .. }
                            | WriteJob::Disconnect(body) => {
                                horizon_protocol::buf::Reader::new(body).varint().ok()
                            }
                            _ => None,
                        };
                        let enabled = !matches!(&job, WriteJob::Transition { .. });
                        writer.set_adapter_extra_interceptor(Box::new(move |wire_id, body| {
                            use super::verification_queue::Disposition;
                            use horizon_protocol::connection::OutboundAction;
                            // Legacy sneak commands accompany PLAYER_INPUT; treat them
                            // as movement rather than prompting on every input tick.
                            let classification_id = if state == horizon_protocol::State::Play
                                && source
                                    == Some(horizon_protocol::ids::play::serverbound::PLAYER_INPUT)
                            {
                                source.unwrap()
                            } else {
                                version.serverbound_id_up(state, wire_id).unwrap_or(-1)
                            };
                            let decision = gate.queue.lock().unwrap().inspect_with_wire(
                                generation,
                                state,
                                wire_id,
                                body,
                                true,
                                enabled,
                                gate.gate_movement,
                                gate.record_history,
                                Some(version),
                                classification_id,
                            );
                            match decision {
                                Disposition::Pass => OutboundAction::Send,
                                Disposition::Held(_) => OutboundAction::Drop,
                                Disposition::Refused => OutboundAction::Fail(
                                    "outbound verification queue is full".into(),
                                ),
                            }
                        }));
                    }
                    let result = match job {
                        WriteJob::Packet(body) => {
                            let pass = verification.as_ref().map_or(Ok(true), |gate| {
                                inspect_verification(
                                    gate,
                                    worker_phase.0,
                                    worker_phase.1,
                                    &body,
                                    false,
                                    true,
                                )
                            });
                            pass.and_then(|pass| if pass { writer.send(&body) } else { Ok(()) })
                        }
                        WriteJob::Disconnect(body) => writer.send(&body),
                        WriteJob::Contents(contents) => writer.send_contents(&contents),
                        WriteJob::InspectedContents { body, contents } => {
                            let pass = verification.as_ref().map_or(Ok(true), |gate| {
                                inspect_verification(
                                    gate,
                                    worker_phase.0,
                                    worker_phase.1,
                                    &body,
                                    true,
                                    true,
                                )
                            });
                            pass.and_then(|pass| {
                                if pass {
                                    writer.send_prepared(&body, &contents)
                                } else {
                                    Ok(())
                                }
                            })
                        }
                        WriteJob::Transition {
                            body,
                            phase,
                            generation,
                        } => {
                            // Invalidate old-phase decisions before displaying the ACK:
                            // none can safely be released in the next incarnation. The
                            // writer waits here, keeping all new-phase jobs behind the ACK.
                            let action = if let Some(gate) = &verification {
                                gate.queue.lock().unwrap().invalidate();
                                let state = match worker_phase.1 {
                                    Phase::Configuration => horizon_protocol::State::Configuration,
                                    Phase::Play => horizon_protocol::State::Play,
                                };
                                match horizon_protocol::buf::Reader::new(&body).varint() {
                                    Ok(id) => gate.inspect_early(state, id, &body, None),
                                    Err(error) => {
                                        horizon_protocol::connection::OutboundAction::Fail(
                                            error.to_string(),
                                        )
                                    }
                                }
                            } else {
                                horizon_protocol::connection::OutboundAction::Send
                            };
                            use horizon_protocol::connection::OutboundAction;
                            let sent = match action {
                                OutboundAction::Send => writer.send(&body),
                                OutboundAction::Modify(replacement) => writer.send(&replacement),
                                OutboundAction::Drop => {
                                    Err(Error::new("transition acknowledgement rejected"))
                                }
                                OutboundAction::Fail(message) => Err(Error::new(message)),
                            };
                            if sent.is_ok() {
                                worker_phase = (generation, phase);
                            }
                            sent
                        }
                        WriteJob::Approved { body, prepared } => {
                            if prepared {
                                writer.send_prepared_approved(&body)
                            } else {
                                writer.send_approved(&body)
                            }
                        }
                    };
                    #[cfg(any(test, feature = "test-payload-probe"))]
                    {
                        if result.is_ok() {
                            writing[1].fetch_add(1, Ordering::Relaxed);
                        }
                        writing[2].store(0, Ordering::Relaxed);
                        writing[3].store(0, Ordering::Relaxed);
                    }
                    if result.is_err() || disconnect {
                        running.store(false, Ordering::Release);
                        writer.shutdown();
                        break;
                    }
                }
                if let Some(gate) = &verification {
                    gate.queue.lock().unwrap().invalidate();
                }
                writer
            })
            .map_err(|error| Error::new(format!("cannot start client writer: {error}")))?;
        Ok(Self(Arc::new(Inner {
            #[cfg(any(test, feature = "test-payload-probe"))]
            probe,
            sender: Mutex::new(Some(sender)),
            worker: Mutex::new(Some(worker)),
            retired: AtomicBool::new(false),
            terminal: AtomicBool::new(false),
            framing,
            inspect_prepared,
            closer,
            verification,
            alive,
            version,
            secure_chat,
            phase: Mutex::new((0, initial_phase)),
        })))
    }
    /// Stop acceptance, cancel unpublished reservations and drain published writes.
    pub(crate) fn drain_and_take(&self) -> Result<ConnWriter> {
        let mut sender = self.sender.lock().unwrap();
        self.retired.store(true, Ordering::Release);
        sender.take();
        drop(sender);
        let worker = self
            .worker
            .lock()
            .unwrap()
            .take()
            .ok_or_else(|| Error::new("writer already taken"))?;
        let writer = worker.join().map_err(|_| Error::new("writer panicked"))?;
        if !self.alive.swap(false, Ordering::AcqRel) {
            return Err(Error::new("writer disconnected"));
        }
        Ok(writer)
    }
    pub(crate) fn is_terminal(&self) -> bool {
        self.terminal.load(Ordering::Acquire)
    }
    pub(crate) fn framing(&self) -> Framing {
        self.framing
    }
    pub(crate) fn payload_capacity(&self) -> usize {
        CAPACITY
    }
    pub(crate) fn server_version(&self) -> ServerVersion {
        self.version
    }
    pub(crate) fn legacy_secure_chat_enforcement(&self) -> Option<bool> {
        (self.secure_chat)()
    }
    pub(crate) fn shutdown(&self) {
        if self.retired.load(Ordering::Acquire) {
            return;
        }
        self.alive.store(false, Ordering::Release);
        if let Some(gate) = &self.verification {
            gate.cancel();
        }
        if !self.retired.load(Ordering::Acquire) {
            self.closer.close();
        }
        self.sender.lock().unwrap().take();
    }
    pub(crate) fn send(&self, body: &[u8]) -> Result<()> {
        if !self.alive.load(Ordering::Acquire) {
            return Err(Error::new("client writer disconnected"));
        }
        let owned = body.to_vec();
        let capacity = owned.capacity();
        let sender = self.sender.lock().unwrap();
        let Some(sender) = sender.as_ref() else {
            return Err(Error::new("writer retired"));
        };
        match sender.try_send(WriteJob::Packet(owned), capacity) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                self.alive.store(false, Ordering::Release);
                self.closer.close();
                Err(Error::new("client writer backpressure"))
            }
            Err(TrySendError::Disconnected(_)) => Err(Error::new("client writer disconnected")),
        }
    }
    /// Enqueue a user-approved packet on this exact writer, only while the
    /// protocol incarnation in which it was captured remains active. The phase
    /// lock orders this publication against transition ACKs. `prepared` retains
    /// the original payload path's adapter-bypass semantics.
    pub(crate) fn release_approved(
        &self,
        generation: u64,
        protocol: Phase,
        body: Vec<u8>,
        prepared: bool,
    ) -> Result<()> {
        let phase = self.phase.lock().unwrap();
        if *phase != (generation, protocol) {
            return Err(Error::new(
                "verification packet belongs to a stale protocol phase",
            ));
        }
        if body.is_empty() {
            return Err(Error::new("verification packet body is empty"));
        }
        // Reject malformed oversized edits before they can terminate the writer.
        self.framing.contents(&body)?;
        let sender = self.sender.lock().unwrap();
        if !self.alive.load(Ordering::Acquire) {
            return Err(Error::new("client writer disconnected"));
        }
        let queue = sender
            .as_ref()
            .ok_or_else(|| Error::new("writer retired"))?;
        let capacity = body.capacity();
        queue
            .try_send(WriteJob::Approved { body, prepared }, capacity)
            .map_err(|error| match error {
                TrySendError::Full(_) => Error::new("client writer backpressure"),
                TrySendError::Disconnected(_) => Error::new("client writer disconnected"),
            })
    }

    pub(crate) fn disconnect(&self, body: Vec<u8>) {
        let mut sender = self.sender.lock().unwrap();
        self.terminal.store(true, Ordering::Release);
        let Some(queue) = sender.take() else {
            return;
        };
        let bytes = body.capacity();
        if queue.try_send(WriteJob::Disconnect(body), bytes).is_err() {
            self.closer.close();
        }
    }
    pub(crate) fn prepare_payload(
        &self,
        body: Vec<u8>,
        id: &PayloadId,
    ) -> std::result::Result<PreparedPayload, PayloadSendError> {
        self.prepare_contents(body)
            .map_err(|failure| match failure {
                PrepareFailure::Closed => PayloadSendError::Disconnected,
                PrepareFailure::Full => PayloadSendError::Backpressure,
                PrepareFailure::Encode(error) => {
                    if let Some(detail) = error.frame_limit() {
                        PayloadSendError::FrameTooLarge {
                            id: id.clone(),
                            stage: match detail.stage {
                                FrameSize::Encoded => PayloadFrameStage::Encoded,
                                FrameSize::Uncompressed => PayloadFrameStage::Uncompressed,
                            },
                            size: detail.size as u64,
                            limit: detail.limit as u64,
                        }
                    } else {
                        PayloadSendError::EncodeFailed(error.to_string())
                    }
                }
            })
    }
    fn prepare_contents(
        &self,
        body: Vec<u8>,
    ) -> std::result::Result<PreparedPayload, PrepareFailure> {
        if !self.alive.load(Ordering::Acquire) {
            return Err(PrepareFailure::Closed);
        }
        let job = if self.inspect_prepared {
            let contents = self
                .framing
                .contents(&body)
                .map_err(PrepareFailure::Encode)?;
            WriteJob::InspectedContents { body, contents }
        } else {
            let contents = self
                .framing
                .contents_owned(body)
                .map_err(PrepareFailure::Encode)?;
            WriteJob::Contents(contents)
        };
        self.prepare_job(job)
    }
    fn prepare_job(&self, job: WriteJob) -> std::result::Result<PreparedPayload, PrepareFailure> {
        if !self.alive.load(Ordering::Acquire) {
            return Err(PrepareFailure::Closed);
        }
        let capacity = match &job {
            WriteJob::Packet(bytes) | WriteJob::Contents(bytes) | WriteJob::Disconnect(bytes) => {
                bytes.capacity()
            }
            WriteJob::InspectedContents { body, contents } => {
                body.capacity().saturating_add(contents.capacity())
            }
            WriteJob::Approved { body, .. } | WriteJob::Transition { body, .. } => body.capacity(),
        };
        let sender = self.sender.lock().unwrap();
        let permit = sender
            .as_ref()
            .ok_or(PrepareFailure::Closed)?
            .reserve(capacity.saturating_add(PUBLICATION_OVERHEAD))
            .map_err(|error| match error {
                ReserveError::Full => PrepareFailure::Full,
                ReserveError::Disconnected => PrepareFailure::Closed,
            })?;
        Ok(PreparedPayload {
            permit,
            job,
            alive: self.alive.clone(),
        })
    }
}
#[cfg(test)]
mod tests;

impl Drop for Inner {
    fn drop(&mut self) {
        if !self.retired.load(Ordering::Acquire) && !self.terminal.load(Ordering::Acquire) {
            if let Some(gate) = &self.verification {
                gate.cancel();
            }
            self.closer.close();
        }
    }
}
