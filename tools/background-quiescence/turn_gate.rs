//! Standalone experiment: revoke admission and observe when one turn has ended.
//! This is not wired into Android or the game; the owner must use it consistently.
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket { serial: u64, epoch: u64 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { InvalidSerial, AlreadyOpen, Busy, Stale, Exhausted, Poisoned }

#[derive(Default)]
struct State {
    epoch: u64,
    active: Option<Ticket>,
    in_flight: bool,
}

#[derive(Default)]
pub struct Gate { state: Mutex<State> }

impl Gate {
    /// Only the lifecycle owner may open; it must not reopen a stopped session.
    pub fn open(&self, serial: u64) -> Result<Ticket, Error> {
        if serial == 0 { return Err(Error::InvalidSerial); }
        let mut state = self.state.lock().map_err(|_| Error::Poisoned)?;
        if state.active.is_some() { return Err(Error::AlreadyOpen); }
        if state.in_flight { return Err(Error::Busy); }
        let epoch = state.epoch.checked_add(1).ok_or(Error::Exhausted)?;
        state.epoch = epoch;
        let ticket = Ticket { serial, epoch };
        state.active = Some(ticket);
        Ok(ticket)
    }

    /// At most one turn per gate. Work must end before its guard is dropped.
    pub fn begin(&self, ticket: Ticket) -> Result<Turn<'_>, Error> {
        let mut state = self.state.lock().map_err(|_| Error::Poisoned)?;
        if state.active != Some(ticket) { return Err(Error::Stale); }
        if state.in_flight { return Err(Error::Busy); }
        state.in_flight = true;
        Ok(Turn { gate: self })
    }

    /// Atomically refuse later begins for this ticket. Does not interrupt a turn.
    pub fn revoke(&self, ticket: Ticket) -> Result<bool, Error> {
        let mut state = self.state.lock().map_err(|_| Error::Poisoned)?;
        if state.active != Some(ticket) { return Err(Error::Stale); }
        state.active = None;
        Ok(!state.in_flight)
    }

    /// A snapshot: true only when closed and the admitted turn has finished.
    pub fn quiescent(&self) -> Result<bool, Error> {
        let state = self.state.lock().map_err(|_| Error::Poisoned)?;
        Ok(state.active.is_none() && !state.in_flight)
    }
}

#[must_use = "dropping the guard ends the admitted turn"]
pub struct Turn<'a> { gate: &'a Gate }
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        // Clear the lease even on poison; all public operations still fail closed.
        let mut state = self.gate.state.lock().unwrap_or_else(|poison| poison.into_inner());
        state.in_flight = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn revoke_does_not_claim_an_inflight_turn_is_done() {
        let gate = Gate::default();
        let ticket = gate.open(1).unwrap();
        let turn = gate.begin(ticket).unwrap();
        assert_eq!(gate.revoke(ticket), Ok(false));
        assert_eq!(gate.quiescent(), Ok(false));
        assert!(matches!(gate.begin(ticket), Err(Error::Stale)));
        drop(turn);
        assert_eq!(gate.quiescent(), Ok(true));
    }
}
