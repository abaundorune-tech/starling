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

/// Capture the actual post-input movement. Analog motion may be present even
/// when the network's eight-direction input bits are all zero.
pub(crate) fn from_input(bits: u8, yaw: f32, analog: Option<[f32; 2]>, ready: bool) -> Movement {
    let mut m = Movement { active: true, forward: bits & 1 != 0, backward: bits & 2 != 0,
        left: bits & 4 != 0, right: bits & 8 != 0, jump: bits & 16 != 0, yaw, analog };
    if let Some([left, forward]) = analog && left.is_finite() && forward.is_finite() {
        // If the clone's server disallows analog input, its nearest Java direction
        // must still move for a small (but non-zero) tilt. Analog-capable clones
        // use the original vector instead of these fallback keys.
        if left.hypot(forward) > 0.0001 {
            let eighth = (left.atan2(forward) / std::f32::consts::FRAC_PI_4).round() as i32;
            let (f, l) = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)][eighth.rem_euclid(8) as usize];
            (m.forward, m.backward, m.left, m.right) = (f > 0, f < 0, l > 0, l < 0);
        } else {
            (m.forward, m.backward, m.left, m.right) = (false, false, false, false);
        }
    }
    gated(m, ready)
}

/// No stale input can survive loss of focus, menus or source change.
pub(crate) fn gated(input: Movement, ready: bool) -> Movement {
    if !ready || !input.active || !input.yaw.is_finite()
        || input.analog.is_some_and(|v| !v.iter().all(|n| n.is_finite()))
    {
        Movement::default()
    } else {
        input
    }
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
        let m = from_input(1 | 8 | 16 | 32 | 64, 45.0, None, true);
        assert!(m.forward && m.right && m.jump);
        assert!(!m.left && !m.backward && m.analog.is_none());
        assert_eq!(from_input(127, 45.0, None, false), Movement::default());
        assert_eq!(from_input(0, 45.0, None, true).jump, false);
    }
    #[test]
    fn small_analog_input_survives_and_has_a_digital_fallback() {
        let m = from_input(0, 90.0, Some([0.0, 0.2]), true);
        assert!(m.forward && !m.backward && !m.left && !m.right);
        assert_eq!(m.analog, Some([0.0, 0.2]));
        let diagonal = from_input(0, 0.0, Some([-0.1, 0.1]), true);
        assert!(diagonal.forward && diagonal.right);
        assert_eq!(from_input(0, 0.0, Some([f32::NAN, 0.1]), true), Movement::default());
        assert_eq!(from_input(0, 0.0, Some([0.0, 0.2]), false), Movement::default());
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
        assert_eq!(gated(Movement::default(), true), Movement::default(), "no sample must not turn the clone");
        assert_eq!(gated(Movement { yaw: f32::NAN, ..m }, true), Movement::default());
        assert_eq!(gated(Movement { analog: Some([0.0, f32::INFINITY]), ..m }, true), Movement::default());
    }
}
