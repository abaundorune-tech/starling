//! Nonblocking admission for a connection's asynchronous writer.
//! The actual queued writer is not wired to this module yet. A caller must hold
//! its physical writer's phase/incarnation gate during admission and publication.
use std::sync::Arc;
use sunrise_protocol::{buf::Reader, State};
use super::verification_queue::{
    Disposition, Resolution, ResolveResult, VerificationControl,
};

pub(crate) struct QueuedGate(pub Arc<VerificationControl>);

pub(crate) enum Admission {
    /// Caller must publish on the same incarnation while still holding its gate.
    Pass,
    /// The queue owns a copy; do not also publish the original.
    Held,
}

pub(crate) enum Decision {
    /// A blocked handshake/login write was woken on its own network thread.
    Early,
    Rejected,
    /// The caller must revalidate the physical writer, phase and generation,
    /// then publish once through the approved path without inspecting it again.
    Release { generation: u64, state: State, prepared: bool, body: Vec<u8> },
}

impl QueuedGate {
    pub(crate) fn admit(
        &self,
        generation: u64,
        state: State,
        body: &[u8],
        prepared: bool,
    ) -> Result<Admission, &'static str> {
        if generation == 0 { return Err("invalid protocol generation"); }
        let id = Reader::new(body).varint().map_err(|_| "invalid packet id")?;
        let mut queue = self.0.queue.lock().map_err(|_| "verification lock failed")?;
        if queue.is_cancelled() { return Err("verification cancelled"); }
        match queue.inspect(generation, state, id, body, prepared, true,
            self.0.gate_movement, self.0.record_history)
        {
            Disposition::Pass => Ok(Admission::Pass),
            Disposition::Held(_) => Ok(Admission::Held),
            Disposition::Refused => Err("verification queue is full"),
        }
    }

    pub(crate) fn resolve(&self, ticket: u64, choice: Resolution) -> Result<Decision, String> {
        if let Some(result) = self.0.resolve_early(ticket, &choice) {
            result?;
            return Ok(Decision::Early);
        }
        let mut queue = self.0.queue.lock().map_err(|_| "verification lock failed")?;
        match queue.resolve(ticket, choice) {
            ResolveResult::Release { generation, state, prepared, body } => {
                Ok(Decision::Release { generation, state, prepared, body })
            }
            ResolveResult::Rejected => Ok(Decision::Rejected),
            ResolveResult::Stale => Err("Packet is no longer current".into()),
            ResolveResult::InvalidReplacement => Err("Invalid packet body".into()),
        }
    }

    /// Call while holding the writer's incarnation gate, before changing phase.
    pub(crate) fn invalidate(&self) -> Result<(), &'static str> {
        let mut queue = self.0.queue.lock().map_err(|_| "verification lock failed")?;
        queue.invalidate();
        Ok(())
    }
}
