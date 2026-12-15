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
