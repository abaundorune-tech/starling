//! Synchronous login gate. Not installed by the shipping connection path yet.
//! The caller must hand over to a fully integrated queued-writer gate before
//! configuration/play, and must cancel this object on disconnect.
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use sunrise_protocol::{connection::ConnWriter, State};
use super::verification_queue::VerificationControl;

/// Connection-local state: phase is set by the network owner, never the UI.
pub(crate) struct EarlyGate {
    phase: Arc<AtomicU8>,
    control: Option<Arc<VerificationControl>>,
}
impl EarlyGate {
    pub(crate) fn install(writer: &mut ConnWriter, control: Arc<VerificationControl>) -> Self {
        let phase = Arc::new(AtomicU8::new(0));
        let hook_phase = phase.clone();
        let hook_control = control.clone();
        writer.set_outbound_interceptor(Box::new(move |id, body| {
            let state = match hook_phase.load(Ordering::Acquire) {
                0 => State::Handshake,
                1 => State::Login,
                _ => State::Configuration,
            };
            hook_control.inspect_early(state, id, body, None)
        }));
        Self { phase, control: Some(control) }
    }
    /// Invoke only after the preceding phase's final packet has been sent.
    pub(crate) fn set_login(&self) {
        self.phase.store(1, Ordering::Release);
    }
    pub(crate) fn set_configuration(&self) {
        self.phase.store(2, Ordering::Release);
    }
    /// The queued path must be installed before the writer can be reused.
    pub(crate) fn handover(mut self, writer: &mut ConnWriter) -> Arc<VerificationControl> {
        writer.clear_outbound_interceptor();
        self.control.take().expect("control held until handover")
    }
}
impl Drop for EarlyGate {
    fn drop(&mut self) {
        if let Some(control) = &self.control {
            control.cancel();
        }
    }
}
