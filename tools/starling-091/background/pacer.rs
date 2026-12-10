//! Bounded pacing for the *experimental*, opt-in Android background tick path.
//! This does not establish Android process lifetime or prove tick handlers safe.
use std::time::Duration;

const INTERVAL: Duration = Duration::from_millis(50);
const MAX_ELAPSED: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub enabled: bool,
    pub detached: bool,
    pub remote_ready: bool,
    pub integrated_world: bool,
    pub transition_pending: bool,
}

impl State {
    pub fn eligible(self) -> bool {
        self.enabled && self.detached && self.remote_ready && !self.integrated_world
            && !self.transition_pending
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Inactive,
    Wait(Duration),
    Tick(Duration),
}

/// No catch-up loop: a stalled process advances by at most five normal ticks.
/// The caller records the actual current time after a Tick, dropping excess lag.
pub fn plan(state: State, elapsed: Duration) -> Action {
    if !state.eligible() {
        return Action::Inactive;
    }
    if elapsed < INTERVAL {
        return Action::Wait(INTERVAL - elapsed);
    }
    Action::Tick(elapsed.min(MAX_ELAPSED))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> State {
        State { enabled: true, detached: true, remote_ready: true,
            integrated_world: false, transition_pending: false }
    }
    #[test]
    fn defaults_to_inactive_when_any_safety_gate_closes() {
        let s = ready();
        for denied in [
            State { enabled: false, ..s }, State { detached: false, ..s },
            State { remote_ready: false, ..s }, State { integrated_world: true, ..s },
            State { transition_pending: true, ..s },
        ] {
            assert_eq!(plan(denied, Duration::from_secs(10)), Action::Inactive);
        }
    }
    #[test]
    fn ticks_at_fifty_ms_without_busy_spinning() {
        assert_eq!(plan(ready(), Duration::ZERO), Action::Wait(INTERVAL));
        assert_eq!(plan(ready(), Duration::from_millis(49)), Action::Wait(Duration::from_millis(1)));
        assert_eq!(plan(ready(), Duration::from_millis(50)), Action::Tick(INTERVAL));
        assert_eq!(plan(ready(), Duration::from_millis(100)), Action::Tick(Duration::from_millis(100)));
    }
    #[test]
    fn long_suspensions_do_not_produce_an_unbounded_catch_up() {
        assert_eq!(plan(ready(), Duration::from_millis(250)), Action::Tick(MAX_ELAPSED));
        assert_eq!(plan(ready(), Duration::from_secs(86400)), Action::Tick(MAX_ELAPSED));
        assert_eq!(plan(ready(), Duration::MAX), Action::Tick(MAX_ELAPSED));
    }
}
