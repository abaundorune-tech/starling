//! Standalone experiment: revoke admission and observe when one turn has ended.
//! This is not wired into Android or the game; the owner must use it consistently.
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Debug)]
pub struct Ticket { owner: Arc<()>, serial: u64, epoch: u64 }
impl PartialEq for Ticket {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner) && self.serial == other.serial && self.epoch == other.epoch
    }
}
impl Eq for Ticket {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { InvalidSerial, AlreadyOpen, Busy, Stale, Exhausted, Poisoned }

#[derive(Default)]
struct State {
    epoch: u64,
    active: Option<Ticket>,
    in_flight: bool,
}

#[derive(Default)]
pub struct Gate { owner: Arc<()>, state: Mutex<State> }

impl Gate {
    // Never recover poison in admission/state queries: callers must fail closed.
    fn lock(&self) -> Result<MutexGuard<'_, State>, Error> {
        self.state.lock().map_err(|_| Error::Poisoned)
    }

    /// Only the lifecycle owner may open; it must not reopen a stopped session.
    pub fn open(&self, serial: u64) -> Result<Ticket, Error> {
        if serial == 0 { return Err(Error::InvalidSerial); }
        let mut state = self.lock()?;
        if state.active.is_some() { return Err(Error::AlreadyOpen); }
        if state.in_flight { return Err(Error::Busy); }
        let epoch = state.epoch.checked_add(1).ok_or(Error::Exhausted)?;
        state.epoch = epoch;
        let ticket = Ticket { owner: Arc::clone(&self.owner), serial, epoch };
        state.active = Some(ticket.clone());
        Ok(ticket)
    }

    /// At most one turn per gate. Work must end before its guard is dropped.
    pub fn begin(&self, ticket: &Ticket) -> Result<Turn<'_>, Error> {
        let mut state = self.lock()?;
        if state.active.as_ref() != Some(ticket) { return Err(Error::Stale); }
        if state.in_flight { return Err(Error::Busy); }
        state.in_flight = true;
        Ok(Turn { gate: self })
    }

    /// Atomically refuse later begins for this ticket. Does not interrupt a turn.
    pub fn revoke(&self, ticket: &Ticket) -> Result<bool, Error> {
        let mut state = self.lock()?;
        if state.active.as_ref() != Some(ticket) { return Err(Error::Stale); }
        state.active = None;
        Ok(!state.in_flight)
    }

    /// A snapshot: true only when closed and the admitted turn has finished.
    pub fn quiescent(&self) -> Result<bool, Error> {
        let state = self.lock()?;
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
        let turn = gate.begin(&ticket).unwrap();
        assert_eq!(gate.revoke(&ticket), Ok(false));
        assert_eq!(gate.quiescent(), Ok(false));
        assert!(matches!(gate.begin(&ticket), Err(Error::Stale)));
        drop(turn);
        assert_eq!(gate.quiescent(), Ok(true));
    }
    #[test]
    fn rejects_overlap_and_reopen_until_the_turn_has_drained() {
        let gate = Gate::default();
        let first = gate.open(9).unwrap();
        let turn = gate.begin(&first).unwrap();
        assert!(matches!(gate.begin(&first), Err(Error::Busy)));
        assert_eq!(gate.open(10), Err(Error::AlreadyOpen));
        assert_eq!(gate.revoke(&first), Ok(false));
        assert_eq!(gate.open(10), Err(Error::Busy));
        drop(turn);
        let second = gate.open(10).unwrap();
        assert_ne!(first, second);
        assert_eq!(gate.revoke(&second), Ok(true));
        assert_eq!(gate.quiescent(), Ok(true));
    }

    #[test]
    fn old_tickets_cannot_revoke_or_enter_reopened_session() {
        let gate = Gate::default();
        let old = gate.open(7).unwrap();
        assert_eq!(gate.revoke(&old), Ok(true));
        let new = gate.open(7).unwrap(); // even a reused serial has a new epoch
        assert_ne!(old, new);
        assert_eq!(gate.revoke(&old), Err(Error::Stale));
        assert!(matches!(gate.begin(&old), Err(Error::Stale)));
        assert!(gate.begin(&new).is_ok());
        assert_eq!(gate.revoke(&new), Ok(true));
    }

    #[test]
    fn revocation_waits_for_a_worker_to_drop_its_guard() {
        use std::sync::mpsc::sync_channel;
        use std::thread;
        let gate = Gate::default();
        let ticket = gate.open(5).unwrap();
        let (started_tx, started_rx) = sync_channel(0);
        let (finish_tx, finish_rx) = sync_channel(0);
        thread::scope(|scope| {
            let worker_gate = &gate;
            let worker_ticket = ticket.clone();
            scope.spawn(move || {
                let _turn = worker_gate.begin(&worker_ticket).unwrap();
                started_tx.send(()).unwrap();
                finish_rx.recv().unwrap();
            });
            started_rx.recv().unwrap();
            assert_eq!(gate.revoke(&ticket), Ok(false));
            assert_eq!(gate.quiescent(), Ok(false));
            assert!(matches!(gate.begin(&ticket), Err(Error::Stale)));
            finish_tx.send(()).unwrap();
        });
        assert_eq!(gate.quiescent(), Ok(true));
    }

    #[test]
    fn panic_in_work_releases_lease_after_unwinding() {
        let gate = Gate::default();
        let ticket = gate.open(3).unwrap();
        let result = std::panic::catch_unwind(|| {
            let _turn = gate.begin(&ticket).unwrap();
            panic!("synthetic work failure");
        });
        assert!(result.is_err());
        assert_eq!(gate.revoke(&ticket), Ok(true));
        assert_eq!(gate.quiescent(), Ok(true));
    }

    #[test]
    fn invalid_serial_and_exhausted_epoch_fail_closed() {
        let gate = Gate::default();
        assert_eq!(gate.open(0), Err(Error::InvalidSerial));
        gate.state.lock().unwrap().epoch = u64::MAX;
        assert_eq!(gate.open(1), Err(Error::Exhausted));
        assert_eq!(gate.quiescent(), Ok(true));
    }

    #[test]
    fn leaked_guard_never_falsely_reports_quiescence() {
        let gate = Gate::default();
        let ticket = gate.open(1).unwrap();
        std::mem::forget(gate.begin(&ticket).unwrap());
        assert_eq!(gate.revoke(&ticket), Ok(false));
        assert_eq!(gate.quiescent(), Ok(false));
        assert_eq!(gate.open(2), Err(Error::Busy));
    }

    #[test]
    fn poisoned_state_never_reopens_even_if_a_guard_is_dropped() {
        let gate = Gate::default();
        let ticket = gate.open(1).unwrap();
        let turn = gate.begin(&ticket).unwrap();
        let result = std::panic::catch_unwind(|| {
            let _locked = gate.state.lock().unwrap();
            panic!("synthetic poison");
        });
        assert!(result.is_err());
        drop(turn); // drop must not panic during unwinding, even if poisoned
        assert_eq!(gate.open(2), Err(Error::Poisoned));
        assert!(matches!(gate.begin(&ticket), Err(Error::Poisoned)));
        assert_eq!(gate.revoke(&ticket), Err(Error::Poisoned));
        assert_eq!(gate.quiescent(), Err(Error::Poisoned));
    }

    #[test]
    fn simultaneous_admissions_allow_exactly_one_worker() {
        use std::sync::Barrier;
        use std::thread;
        for _ in 0..32 {
            let gate = Gate::default();
            let ticket = gate.open(1).unwrap();
            let barrier = Barrier::new(2);
            thread::scope(|scope| {
                let worker = || {
                    let result = gate.begin(&ticket);
                    // Retain any successful guard until both attempts finished.
                    barrier.wait();
                    result.is_ok()
                };
                let a = scope.spawn(worker);
                let b = scope.spawn(worker);
                assert_ne!(a.join().unwrap(), b.join().unwrap());
            });
            assert_eq!(gate.revoke(&ticket), Ok(true));
        }
    }

    #[test]
    fn tickets_cannot_be_used_on_another_gate() {
        let a = Gate::default();
        let b = Gate::default();
        let a_ticket = a.open(1).unwrap();
        let b_ticket = b.open(1).unwrap();
        assert_ne!(a_ticket, b_ticket);
        assert!(matches!(b.begin(&a_ticket), Err(Error::Stale)));
        assert_eq!(b.revoke(&a_ticket), Err(Error::Stale));
        assert_eq!(b.revoke(&b_ticket), Ok(true));
        assert_eq!(a.revoke(&a_ticket), Ok(true));
    }

}
