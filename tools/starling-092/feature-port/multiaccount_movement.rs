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
