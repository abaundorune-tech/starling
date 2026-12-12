//! Sequential actor-state model, NOT an actor implementation or a game integration.
//! A real owner must serialize commands, route tickets to the correct owner,
//! retain the actual work until Finish and acknowledge revocation explicitly.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ticket { serial: u64, epoch: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command { Open(u64), Begin(Ticket), Revoke(Ticket), Finish(Ticket), Query }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reply { Opened(Ticket), Begun, Revoked(bool), Finished, Quiescent(bool), Invalid, Busy, Stale, Exhausted }

#[derive(Default)]
struct ActorModel { epoch: u64, active: Option<Ticket>, in_flight: Option<Ticket> }
impl ActorModel {
    fn apply(&mut self, command: Command) -> Reply {
        match command {
            Command::Open(0) => Reply::Invalid,
            Command::Open(serial) => {
                if self.active.is_some() || self.in_flight.is_some() { return Reply::Busy; }
                let Some(epoch) = self.epoch.checked_add(1) else { return Reply::Exhausted; };
                self.epoch = epoch;
                let ticket = Ticket { serial, epoch };
                self.active = Some(ticket);
                Reply::Opened(ticket)
            }
            Command::Begin(ticket) => {
                if self.active != Some(ticket) { return Reply::Stale; }
                if self.in_flight.is_some() { return Reply::Busy; }
                self.in_flight = Some(ticket);
                Reply::Begun
            }
            Command::Revoke(ticket) => {
                if self.active != Some(ticket) { return Reply::Stale; }
                self.active = None;
                Reply::Revoked(self.in_flight.is_none())
            }
            Command::Finish(ticket) => {
                if self.in_flight != Some(ticket) { return Reply::Stale; }
                self.in_flight = None;
                Reply::Finished
            }
            Command::Query => Reply::Quiescent(self.active.is_none() && self.in_flight.is_none()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owner_orders_revoke_finish_and_new_open() {
        let mut actor = ActorModel::default();
        let Reply::Opened(old) = actor.apply(Command::Open(1)) else { panic!("open"); };
        assert_eq!(actor.apply(Command::Begin(old)), Reply::Begun);
        assert_eq!(actor.apply(Command::Revoke(old)), Reply::Revoked(false));
        assert_eq!(actor.apply(Command::Query), Reply::Quiescent(false));
        assert_eq!(actor.apply(Command::Open(2)), Reply::Busy);
        assert_eq!(actor.apply(Command::Finish(old)), Reply::Finished);
        assert_eq!(actor.apply(Command::Query), Reply::Quiescent(true));
        let Reply::Opened(new) = actor.apply(Command::Open(1)) else { panic!("reopen"); };
        assert_ne!(old, new);
        assert_eq!(actor.apply(Command::Revoke(old)), Reply::Stale);
        assert_eq!(actor.apply(Command::Begin(new)), Reply::Begun);
        assert_eq!(actor.apply(Command::Finish(old)), Reply::Stale);
        assert_eq!(actor.apply(Command::Finish(new)), Reply::Finished);
        assert_eq!(actor.apply(Command::Revoke(new)), Reply::Revoked(true));
    }
    #[test]
    fn invalid_duplicate_and_exhausted_requests_fail_closed() {
        let mut actor = ActorModel::default();
        assert_eq!(actor.apply(Command::Open(0)), Reply::Invalid);
        let Reply::Opened(t) = actor.apply(Command::Open(4)) else { panic!("open"); };
        assert_eq!(actor.apply(Command::Begin(t)), Reply::Begun);
        assert_eq!(actor.apply(Command::Begin(t)), Reply::Busy);
        assert_eq!(actor.apply(Command::Finish(t)), Reply::Finished);
        assert_eq!(actor.apply(Command::Revoke(t)), Reply::Revoked(true));
        actor.epoch = u64::MAX;
        assert_eq!(actor.apply(Command::Open(5)), Reply::Exhausted);
        assert_eq!(actor.apply(Command::Query), Reply::Quiescent(true));
    }
}
