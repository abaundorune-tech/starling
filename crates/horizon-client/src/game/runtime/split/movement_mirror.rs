//! Walking and jumping only, without pathfinding or interaction actions.

/// A closed allowlist: no buttons for mining, attacking, using, inventory, or commands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Movement {
    pub active: bool,
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub analog: Option<[f32; 2]>,
    pub yaw: f32,
}

/// Packet input bits represent the visible player's processed keyboard, touch, and pad.
/// Only directional movement and jump are copied; attack and interaction are never included.
pub(crate) fn from_input(bits: u8, yaw: f32, ready: bool) -> Movement {
    gated(Movement { active: true, forward: bits & 1 != 0, backward: bits & 2 != 0,
        left: bits & 4 != 0, right: bits & 8 != 0, jump: bits & 16 != 0,
        yaw, analog: None }, ready)
}

/// No stale input can survive loss of focus, menus or source change.
pub(crate) fn gated(mut input: Movement, ready: bool) -> Movement {
    if !ready || !input.yaw.is_finite() || input.analog.is_some_and(|v| !v.iter().all(|n| n.is_finite())) {
        input = Movement::default();
    }
    else { input.active = true; }
    input
}

/// Both ends are tied to connection serials, not just account names.
pub(crate) fn same_sessions(expected_source: (u128, u64), expected_target: u64,
    source: Option<(u128, u64)>, target: Option<u64>, target_visible: bool) -> bool {
    !target_visible && source == Some(expected_source) && target == Some(expected_target)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn processed_touch_and_keyboard_bits_copy_only_movement_and_jump() {
        let m = from_input(1 | 8 | 16 | 32 | 64, 45.0, true);
        assert!(m.forward && m.right && m.jump);
        assert!(!m.left && !m.backward && m.analog.is_none());
        assert_eq!(from_input(127, 45.0, false), Movement::default());
        assert_eq!(from_input(0, 45.0, true).jump, false);
    }
    #[test]
    fn replacement_connections_or_selecting_the_clone_cancel_copying() {
        let ok = |s, t, visible| same_sessions((10, 20), 30, s, t, visible);
        assert!(ok(Some((10, 20)), Some(30), false));
        assert!(!ok(Some((10, 21)), Some(30), false));
        assert!(!ok(Some((11, 20)), Some(30), false));
        assert!(!ok(Some((10, 20)), Some(31), false));
        assert!(!ok(None, Some(30), false));
        assert!(!ok(Some((10, 20)), None, false));
        assert!(!ok(Some((10, 20)), Some(30), true));
    }
    #[test]
    fn movement_and_analog_survive_but_invalid_or_inactive_input_is_cleared() {
        let m = Movement { active: true, forward: true, jump: true, analog: Some([0.3, 0.8]), yaw: 90.0, ..Movement::default() };
        assert_eq!(gated(m, true), m);
        assert_eq!(gated(m, false), Movement::default());
        assert_eq!(gated(Movement { yaw: f32::NAN, ..m }, true), Movement::default());
        assert_eq!(gated(Movement { analog: Some([0.0, f32::INFINITY]), ..m }, true), Movement::default());
    }
}
