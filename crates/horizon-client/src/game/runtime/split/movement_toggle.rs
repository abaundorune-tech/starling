//! Mutually exclusive, per-clone movement switches.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Off,
    Follow,
    Mirror,
}

/// Pressing the active switch turns it off; another switch replaces the active one.
pub(crate) fn toggled(current: Mode, requested: Mode) -> Mode {
    if requested == Mode::Off || requested == current { Mode::Off } else { requested }
}

/// Only these local controls change state in place. Navigation still opens its own screen.
pub(crate) fn stays_open(id: &str) -> bool {
    matches!(id, "starling:multiaccount_send_inline" | "starling:multiaccount_follow"
        | "starling:multiaccount_mirror" | "starling:multiaccount_follow_stop"
        | "starling:multiaccount_start" | "starling:multiaccount_stop")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_switch_at_a_time_and_press_again_turns_it_off() {
        assert_eq!(toggled(Mode::Off, Mode::Follow), Mode::Follow);
        assert_eq!(toggled(Mode::Follow, Mode::Follow), Mode::Off);
        assert_eq!(toggled(Mode::Off, Mode::Mirror), Mode::Mirror);
        assert_eq!(toggled(Mode::Mirror, Mode::Mirror), Mode::Off);
        assert_eq!(toggled(Mode::Follow, Mode::Mirror), Mode::Mirror);
        assert_eq!(toggled(Mode::Mirror, Mode::Follow), Mode::Follow);
        assert_eq!(toggled(Mode::Follow, Mode::Off), Mode::Off);
    }
    #[test]
    fn controls_stay_open_but_navigation_does_not() {
        assert!(stays_open("starling:multiaccount_follow"));
        assert!(stays_open("starling:multiaccount_mirror"));
        assert!(stays_open("starling:multiaccount_start"));
        assert!(stays_open("starling:multiaccount_stop"));
        assert!(!stays_open("starling:multiaccount_view"));
        assert!(!stays_open("starling:multiaccount_inventory"));
        assert!(!stays_open("server:unknown"));
    }
}
