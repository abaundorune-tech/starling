//! Bounded, nonblocking storage for outbound verification decisions.
//!
//! This is intentionally independent of socket IO and the UI. A networking
//! caller must preserve the connection and protocol incarnation when submitting
//! a released packet, and must not feed that packet through the gate again.
use super::verification_policy::{self, Decision};
use horizon_protocol::State;
use std::{
    collections::VecDeque,
    sync::{Condvar, Mutex},
};

/// Maximum original packet bytes retained while awaiting decisions. At most
/// one additional draft, also bounded by this limit, can exist for the head.
pub const MAX_PENDING_BYTES: usize = 16 * 1024 * 1024;
/// Prevent small packets from using unbounded per-entry overhead.
pub const MAX_PENDING_PACKETS: usize = 1024;
/// Maximum number of recent packets in the optional inspection history.
pub const MAX_HISTORY_PACKETS: usize = 256;
/// Maximum payload bytes retained in history, independent of the pending queue.
pub const MAX_HISTORY_BYTES: usize = 16 * 1024 * 1024;

/// A packet waiting for a decision, including its original state and full body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingPacket {
    /// Monotonic id within this queue; never reused.
    pub ticket: u64,
    /// Protocol generation supplied by the connection. A reconnect or a
    /// configuration transition must invalidate old pending packets.
    pub generation: u64,
    /// The protocol state in which the body was generated.
    pub state: State,
    /// Packet id in the current client's protocol, not an old server's wire id.
    pub packet_id: i32,
    /// Set when the body is an adapter-generated packet in old wire numbering.
    pub wire_version: Option<horizon_protocol::adapter::ServerVersion>,
    /// Synchronous pre-writer packet: rejecting it aborts the connection.
    pub early: bool,
    /// Whether the packet came from the pre-framed payload path.
    pub prepared: bool,
    /// Full packet body including its encoded id.
    pub body: Vec<u8>,
    /// An unsent edit, also used for fixed-size raw pages. The original remains intact.
    pub draft: Option<Vec<u8>>,
}

/// A history entry; large packets may be represented only by a prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    /// Monotonic identifier, so an evicted entry cannot select another packet.
    pub sequence: u64,
    pub state: State,
    pub packet_id: i32,
    pub wire_version: Option<horizon_protocol::adapter::ServerVersion>,
    pub body_prefix: Vec<u8>,
    pub body_len: usize,
    pub disposition: Disposition,
}

/// The immediate result of examining a packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    /// No decision is required; the writer may send the original body.
    Pass,
    /// A full copy has been retained and must not be sent yet.
    Held(u64),
    /// The bounded queue was full; do not send the packet silently.
    Refused,
}

/// What the player chose for the first waiting packet.
pub enum Resolution {
    Send,
    Reject,
    /// A complete replacement body, including the encoded packet id.
    Replace(Vec<u8>),
}

/// An explicit result prevents a stale UI action from releasing another packet.
#[derive(Debug, PartialEq, Eq)]
pub enum ResolveResult {
    /// Packet to submit through the same physical writer without re-gating.
    Release {
        generation: u64,
        state: State,
        prepared: bool,
        body: Vec<u8>,
    },
    Rejected,
    /// The queue changed since the UI displayed the packet.
    Stale,
    /// A replacement was empty or exceeded the queue's maximum size.
    InvalidReplacement,
}

/// Shared state of one verification-enabled physical connection.
/// Logging is explicit because packet data can contain sensitive information.
pub struct VerificationControl {
    pub(crate) queue: Mutex<VerificationQueue>,
    early_wakeup: Condvar,
    pub gate_movement: bool,
    pub record_history: bool,
}
impl VerificationControl {
    pub fn new(gate_movement: bool, record_history: bool) -> Self {
        Self {
            queue: Mutex::new(VerificationQueue::default()),
            early_wakeup: Condvar::new(),
            gate_movement,
            record_history,
        }
    }
    /// A copy of the first waiting packet suitable for a UI snapshot.
    pub fn front(&self) -> Option<PendingPacket> {
        self.queue.lock().unwrap().front().cloned()
    }
    pub fn pending_len(&self) -> usize {
        self.queue.lock().unwrap().pending_len()
    }
    /// Stage a validated, complete edited body for the current ticket, leaving
    /// its original untouched. A draft can never exceed the pending byte cap.
    pub fn stage_body(&self, ticket: u64, body: Vec<u8>) -> Result<(), &'static str> {
        if body.is_empty() || body.len() > MAX_PENDING_BYTES {
            return Err("Invalid packet body");
        }
        let mut queue = self.queue.lock().unwrap();
        let packet = queue
            .pending
            .front_mut()
            .filter(|p| p.ticket == ticket)
            .ok_or("Packet is no longer current")?;
        packet.draft = Some(body);
        Ok(())
    }
    /// Stage a fixed-size page without modifying the original packet. Only the
    /// current ticket can be changed, and invalid edits are transactional.
    pub fn stage_page(
        &self,
        ticket: u64,
        start: usize,
        bytes: &[u8],
    ) -> Result<Vec<u8>, &'static str> {
        let mut queue = self.queue.lock().unwrap();
        let packet = queue
            .pending
            .front_mut()
            .filter(|p| p.ticket == ticket)
            .ok_or("Packet is no longer current")?;
        let end = start.checked_add(bytes.len()).ok_or("Invalid page")?;
        let length = packet.draft.as_ref().map_or(packet.body.len(), Vec::len);
        if bytes.is_empty() || start >= length || end > length {
            return Err("Invalid page");
        }
        let draft = packet.draft.get_or_insert_with(|| packet.body.clone());
        draft[start..end].copy_from_slice(bytes);
        Ok(draft.clone())
    }

    /// Synchronous handshake/login writes happen on the network thread, before
    /// a QueuedWriter exists. Wait here (never on the render thread) so the
    /// real writer retains framing, encryption and adapter ordering.
    pub(crate) fn inspect_early(
        &self,
        state: State,
        id: i32,
        body: &[u8],
        wire_version: Option<horizon_protocol::adapter::ServerVersion>,
    ) -> horizon_protocol::connection::OutboundAction {
        use horizon_protocol::connection::OutboundAction;
        let mut queue = self.queue.lock().unwrap();
        if queue.cancelled {
            return OutboundAction::Fail("connection cancelled".into());
        }
        let decision = queue.inspect_with_wire(
            0,
            state,
            id,
            body,
            wire_version.is_some(),
            true,
            self.gate_movement,
            self.record_history,
            wire_version,
            wire_version.map_or(id, |version| {
                version.serverbound_id_up(state, id).unwrap_or(-1)
            }),
        );
        let ticket = match decision {
            Disposition::Pass => return OutboundAction::Send,
            Disposition::Refused => {
                return OutboundAction::Fail("outbound verification queue is full".into());
            }
            Disposition::Held(ticket) => ticket,
        };
        queue.early_ticket = Some(ticket);
        if let Some(packet) = queue.pending.back_mut() {
            packet.early = true;
        }
        self.early_wakeup.notify_all();
        loop {
            if queue.cancelled {
                return OutboundAction::Fail("connection cancelled".into());
            }
            if let Some(result) = queue.early_result.take() {
                queue.early_ticket = None;
                return match result {
                    ResolveResult::Release { body: approved, .. } if approved == body => {
                        OutboundAction::Send
                    }
                    ResolveResult::Release { body: approved, .. } => {
                        OutboundAction::Modify(approved)
                    }
                    // Rejecting an early protocol packet must stop the connection:
                    // continuing would advance encryption or protocol state as if sent.
                    _ => OutboundAction::Fail("connection packet rejected".into()),
                };
            }
            queue = self.early_wakeup.wait(queue).unwrap();
        }
    }

    #[cfg(test)]
    pub(crate) fn wait_for_synchronous_ticket(&self) -> Option<u64> {
        let queue = self.queue.lock().unwrap();
        let (queue, _) = self
            .early_wakeup
            .wait_timeout_while(queue, std::time::Duration::from_secs(10), |q| {
                q.early_ticket.is_none() && !q.cancelled
            })
            .unwrap();
        queue.early_ticket
    }

    /// Complete an early write while preserving ownership of the physical socket
    /// on the network thread. None means this is a queued-writer ticket.
    pub(crate) fn resolve_early(
        &self,
        ticket: u64,
        choice: &Resolution,
    ) -> Option<Result<(), String>> {
        let mut queue = self.queue.lock().unwrap();
        if queue.early_ticket != Some(ticket) {
            return None;
        }
        if queue.cancelled || queue.early_result.is_some() {
            return Some(Err("Connection is no longer active".into()));
        }
        let choice = match choice {
            Resolution::Send => Resolution::Send,
            Resolution::Reject => Resolution::Reject,
            Resolution::Replace(body) => Resolution::Replace(body.clone()),
        };
        let result = queue.resolve(ticket, choice);
        match result {
            ResolveResult::InvalidReplacement => Some(Err("Invalid packet body".into())),
            ResolveResult::Stale => Some(Err("Packet is no longer current".into())),
            result => {
                queue.early_result = Some(result);
                self.early_wakeup.notify_all();
                Some(Ok(()))
            }
        }
    }

    /// Wake a pending synchronous write when the session is abandoned.
    pub(crate) fn cancel(&self) {
        let mut queue = self.queue.lock().unwrap();
        queue.cancelled = true;
        queue.invalidate();
        queue.early_result = None;
        self.early_wakeup.notify_all();
    }

    pub fn history(&self) -> Vec<HistoryEntry> {
        self.queue
            .lock()
            .unwrap()
            .history()
            .iter()
            .cloned()
            .collect()
    }
    /// Cheap list snapshots omit packet bytes. Detail retrieval copies just one
    /// retained entry; opening the log never clones the whole 16 MiB budget.
    pub fn history_headers(&self) -> Vec<HistoryEntry> {
        self.queue
            .lock()
            .unwrap()
            .history()
            .iter()
            .map(|entry| HistoryEntry {
                sequence: entry.sequence,
                state: entry.state,
                packet_id: entry.packet_id,
                wire_version: entry.wire_version,
                body_prefix: Vec::new(),
                body_len: entry.body_len,
                disposition: entry.disposition,
            })
            .collect()
    }
    pub fn history_entry(&self, sequence: u64) -> Option<HistoryEntry> {
        self.queue
            .lock()
            .unwrap()
            .history()
            .iter()
            .find(|entry| entry.sequence == sequence)
            .cloned()
    }
}

/// Bounded state protected externally by the caller's synchronization primitive.
#[derive(Default)]
pub struct VerificationQueue {
    pending: VecDeque<PendingPacket>,
    pending_bytes: usize,
    next_ticket: u64,
    history: VecDeque<HistoryEntry>,
    history_bytes: usize,
    next_history_sequence: u64,
    early_ticket: Option<u64>,
    early_result: Option<ResolveResult>,
    cancelled: bool,
}

impl VerificationQueue {
    /// Classify without blocking the network worker. With history disabled this
    /// retains only packets for which the player must make a decision.
    pub fn inspect(
        &mut self,
        generation: u64,
        state: State,
        packet_id: i32,
        body: &[u8],
        prepared: bool,
        enabled: bool,
        gate_movement: bool,
        history: bool,
    ) -> Disposition {
        self.inspect_with_wire(
            generation,
            state,
            packet_id,
            body,
            prepared,
            enabled,
            gate_movement,
            history,
            None,
            packet_id,
        )
    }

    /// Adapter extras are already encoded for the server; classify using a known
    /// pinned id but retain the wire id and never translate the body again.
    pub fn inspect_with_wire(
        &mut self,
        generation: u64,
        state: State,
        packet_id: i32,
        body: &[u8],
        prepared: bool,
        enabled: bool,
        gate_movement: bool,
        history: bool,
        wire_version: Option<horizon_protocol::adapter::ServerVersion>,
        classification_id: i32,
    ) -> Disposition {
        let disposition = if !enabled
            || verification_policy::classify(state, classification_id, gate_movement)
                == Decision::Pass
        {
            Disposition::Pass
        } else if self.pending.len() >= MAX_PENDING_PACKETS
            || body.len() > MAX_PENDING_BYTES.saturating_sub(self.pending_bytes)
            || self.next_ticket == u64::MAX
        {
            Disposition::Refused
        } else {
            self.next_ticket += 1;
            let ticket = self.next_ticket;
            self.pending.push_back(PendingPacket {
                ticket,
                generation,
                state,
                packet_id,
                wire_version,
                early: false,
                prepared,
                body: body.to_vec(),
                draft: None,
            });
            self.pending_bytes += body.len();
            Disposition::Held(ticket)
        };
        if history && self.next_history_sequence != u64::MAX {
            self.next_history_sequence += 1;
            let prefix_len = body.len().min(MAX_HISTORY_BYTES);
            while self.history.len() >= MAX_HISTORY_PACKETS
                || self.history_bytes.saturating_add(prefix_len) > MAX_HISTORY_BYTES
            {
                if let Some(old) = self.history.pop_front() {
                    self.history_bytes -= old.body_prefix.len();
                } else {
                    break;
                }
            }
            self.history.push_back(HistoryEntry {
                sequence: self.next_history_sequence,
                state,
                packet_id,
                wire_version,
                body_prefix: body[..prefix_len].to_vec(),
                body_len: body.len(),
                disposition,
            });
            self.history_bytes += prefix_len;
        }
        disposition
    }

    /// The oldest waiting packet. Only this packet can be resolved so that
    /// user-controlled packets preserve their relative order.
    pub fn front(&self) -> Option<&PendingPacket> {
        self.pending.front()
    }
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }
    pub fn history(&self) -> &VecDeque<HistoryEntry> {
        &self.history
    }
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.history_bytes = 0;
    }

    /// Reject all held packets from a disconnected or superseded connection or
    /// protocol generation. History is kept until the caller clears it.
    pub fn invalidate(&mut self) {
        self.pending.clear();
        self.pending_bytes = 0;
    }

    /// Resolve the displayed head only. Invalid replacements leave it pending.
    pub fn resolve(&mut self, ticket: u64, choice: Resolution) -> ResolveResult {
        if self
            .pending
            .front()
            .is_none_or(|packet| packet.ticket != ticket)
        {
            return ResolveResult::Stale;
        }
        if let Resolution::Replace(body) = &choice {
            if body.is_empty() || body.len() > MAX_PENDING_BYTES {
                return ResolveResult::InvalidReplacement;
            }
        }
        let packet = self.pending.pop_front().expect("front checked");
        self.pending_bytes -= packet.body.len();
        match choice {
            Resolution::Reject => ResolveResult::Rejected,
            Resolution::Send => ResolveResult::Release {
                generation: packet.generation,
                state: packet.state,
                prepared: packet.prepared,
                body: packet.body,
            },
            Resolution::Replace(body) => ResolveResult::Release {
                generation: packet.generation,
                state: packet.state,
                prepared: packet.prepared,
                body,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_protocol::ids::play::serverbound as play;

    fn await_early(control: &VerificationControl) -> u64 {
        let queue = control.queue.lock().unwrap();
        let (queue, wait) = control
            .early_wakeup
            .wait_timeout_while(queue, std::time::Duration::from_secs(5), |q| {
                q.early_ticket.is_none()
            })
            .unwrap();
        assert!(!wait.timed_out(), "early packet did not arrive");
        queue.early_ticket.unwrap()
    }

    #[test]
    fn synchronous_early_packet_waits_and_sends_only_approved_body() {
        use horizon_protocol::connection::{Connection, Pipe};
        use std::{sync::Arc, thread};
        let control = Arc::new(VerificationControl::new(false, true));
        let (a, b) = Pipe::pair();
        let gate = control.clone();
        let worker = thread::spawn(move || {
            let mut c = Connection::local(a);
            c.set_outbound_interceptor(Box::new(move |id, body| {
                gate.inspect_early(State::Login, id, body, None)
            }));
            c.send(&[2, 11]).unwrap();
        });
        let mut peer = Connection::local(b);
        peer.reader
            .set_read_timeout(Some(std::time::Duration::from_millis(50)))
            .unwrap();
        let ticket = await_early(&control);
        assert!(control.front().unwrap().early);
        assert!(
            peer.recv().is_err(),
            "packet must not be sent without approval"
        );
        assert!(
            control
                .resolve_early(ticket, &Resolution::Replace(vec![]))
                .unwrap()
                .is_err()
        );
        assert_eq!(control.front().unwrap().ticket, ticket);
        control
            .resolve_early(ticket, &Resolution::Replace(vec![2, 12]))
            .unwrap()
            .unwrap();
        peer.reader
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        assert_eq!(peer.recv().unwrap(), (2, vec![12]));
        worker.join().unwrap();
        assert_eq!(control.pending_len(), 0);
        assert!(control.resolve_early(ticket, &Resolution::Send).is_none());
    }

    #[test]
    fn synchronous_early_rejection_and_cancellation_wake_the_writer() {
        use horizon_protocol::connection::OutboundAction;
        use std::{sync::Arc, thread};
        for reject in [false, true] {
            let control = Arc::new(VerificationControl::new(false, false));
            let worker_control = control.clone();
            let worker = thread::spawn(move || {
                worker_control.inspect_early(State::Handshake, 0, &[0], None)
            });
            let ticket = await_early(&control);
            if reject {
                control
                    .resolve_early(ticket, &Resolution::Reject)
                    .unwrap()
                    .unwrap();
            } else {
                control.cancel();
            }
            assert!(matches!(worker.join().unwrap(), OutboundAction::Fail(_)));
            assert_eq!(control.pending_len(), 0);
        }
    }

    #[test]
    fn held_packets_do_not_block_movement_or_keepalive_and_resolve_fifo() {
        let mut gate = VerificationQueue::default();
        let first = gate.inspect(
            5,
            State::Play,
            play::CHAT,
            &[play::CHAT as u8, 7],
            false,
            true,
            false,
            true,
        );
        let second = gate.inspect(
            5,
            State::Play,
            play::INTERACT,
            &[play::INTERACT as u8, 8],
            false,
            true,
            false,
            true,
        );
        assert_eq!(
            gate.inspect(
                5,
                State::Play,
                play::KEEP_ALIVE,
                &[play::KEEP_ALIVE as u8],
                false,
                true,
                false,
                true
            ),
            Disposition::Pass
        );
        assert_eq!(
            gate.inspect(
                5,
                State::Play,
                play::MOVE_PLAYER_POS,
                &[play::MOVE_PLAYER_POS as u8],
                false,
                true,
                false,
                true
            ),
            Disposition::Pass
        );
        let (Disposition::Held(a), Disposition::Held(b)) = (first, second) else {
            panic!("packets must be held")
        };
        assert_eq!(gate.resolve(b, Resolution::Send), ResolveResult::Stale);
        assert_eq!(
            gate.resolve(a, Resolution::Replace(Vec::new())),
            ResolveResult::InvalidReplacement
        );
        assert_eq!(
            gate.resolve(a, Resolution::Send),
            ResolveResult::Release {
                generation: 5,
                state: State::Play,
                prepared: false,
                body: vec![play::CHAT as u8, 7]
            }
        );
        assert_eq!(
            gate.resolve(b, Resolution::Replace(vec![play::INTERACT as u8, 9])),
            ResolveResult::Release {
                generation: 5,
                state: State::Play,
                prepared: false,
                body: vec![play::INTERACT as u8, 9]
            }
        );
        assert_eq!(gate.pending_len(), 0);
        assert_eq!(gate.history().len(), 4);
    }

    #[test]
    fn bounded_queue_fails_closed_and_invalidation_makes_tickets_stale() {
        let mut gate = VerificationQueue::default();
        for _ in 0..MAX_PENDING_PACKETS {
            assert!(matches!(
                gate.inspect(1, State::Play, play::CHAT, &[1], false, true, false, false),
                Disposition::Held(_)
            ));
        }
        let ticket = gate.front().unwrap().ticket;
        assert_eq!(
            gate.inspect(1, State::Play, play::CHAT, &[1], false, true, false, false),
            Disposition::Refused
        );
        gate.invalidate();
        assert_eq!(gate.resolve(ticket, Resolution::Send), ResolveResult::Stale);
        assert_ne!(
            gate.inspect(2, State::Play, play::CHAT, &[1], false, true, false, false),
            Disposition::Held(ticket)
        );
        assert_eq!(
            gate.inspect(
                2,
                State::Play,
                play::CHAT,
                &vec![0; MAX_PENDING_BYTES + 1],
                false,
                true,
                false,
                false
            ),
            Disposition::Refused
        );
    }

    #[test]
    fn resized_structural_draft_can_be_edited_in_pages_without_altering_original() {
        let control = VerificationControl::new(false, false);
        let result = control.queue.lock().unwrap().inspect(
            1,
            State::Play,
            play::CHAT,
            &[1, 2],
            false,
            true,
            false,
            false,
        );
        let Disposition::Held(ticket) = result else {
            panic!("expected hold")
        };
        control.stage_body(ticket, vec![1, 2, 3, 4]).unwrap();
        assert_eq!(
            control.stage_page(ticket, 2, &[8, 9]).unwrap(),
            vec![1, 2, 8, 9]
        );
        assert_eq!(control.front().unwrap().body, vec![1, 2]);
        assert!(control.stage_body(ticket + 1, vec![1]).is_err());
    }

    #[test]
    fn paged_draft_never_changes_original_and_stale_ticket_is_refused() {
        let control = VerificationControl::new(false, false);
        let result = control.queue.lock().unwrap().inspect(
            1,
            State::Play,
            play::CHAT,
            &[1, 2, 3, 4],
            false,
            true,
            false,
            false,
        );
        let Disposition::Held(ticket) = result else {
            panic!("expected hold")
        };
        assert!(control.stage_page(ticket + 1, 0, &[7]).is_err());
        assert!(control.stage_page(ticket, usize::MAX, &[7]).is_err());
        assert_eq!(
            control.stage_page(ticket, 1, &[8, 9]).unwrap(),
            vec![1, 8, 9, 4]
        );
        let pending = control.front().unwrap();
        assert_eq!(pending.body, vec![1, 2, 3, 4]);
        assert_eq!(pending.draft, Some(vec![1, 8, 9, 4]));
        assert!(
            matches!(control.queue.lock().unwrap().resolve(ticket, Resolution::Send), ResolveResult::Release { body, .. } if body == vec![1, 2, 3, 4])
        );
    }

    #[test]
    fn wire_packets_keep_wire_identity_and_history_sequences_do_not_repeat() {
        use horizon_protocol::adapter::ServerVersion;
        let mut gate = VerificationQueue::default();
        let version = ServerVersion::V1_21_11;
        let result = gate.inspect_with_wire(
            7,
            State::Play,
            17,
            &[17, 1],
            true,
            true,
            false,
            true,
            Some(version),
            play::INTERACT,
        );
        assert!(matches!(result, Disposition::Held(_)));
        let packet = gate.front().unwrap();
        assert_eq!(packet.wire_version, Some(version));
        assert!(packet.prepared);
        let first = gate.history()[0].sequence;
        gate.clear_history();
        gate.inspect_with_wire(
            7,
            State::Play,
            17,
            &[17, 2],
            true,
            true,
            false,
            true,
            Some(version),
            play::PLAYER_INPUT,
        );
        assert_eq!(gate.history()[0].disposition, Disposition::Pass);
        assert!(gate.history()[0].sequence > first);
        assert_eq!(gate.history()[0].wire_version, Some(version));
    }

    #[test]
    fn history_is_optional_and_bounded() {
        let mut gate = VerificationQueue::default();
        for _ in 0..MAX_HISTORY_PACKETS + 3 {
            gate.inspect(
                0,
                State::Play,
                play::MOVE_PLAYER_POS,
                &[1, 2],
                false,
                true,
                false,
                true,
            );
        }
        assert_eq!(gate.history().len(), MAX_HISTORY_PACKETS);
        gate.inspect(
            0,
            State::Play,
            play::KEEP_ALIVE,
            &vec![5; MAX_HISTORY_BYTES + 1],
            false,
            true,
            false,
            true,
        );
        assert_eq!(gate.history().len(), 1);
        assert_eq!(gate.history()[0].body_prefix.len(), MAX_HISTORY_BYTES);
        assert_eq!(gate.history()[0].body_len, MAX_HISTORY_BYTES + 1);
        gate.clear_history();
        assert!(gate.history().is_empty());
    }
}
