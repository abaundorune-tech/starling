//! Small, deliberately limited movement policy for background helpers.

/// Straight-line steering only. Never chase an absent, distant or vertically separated player.
pub(super) fn follow_yaw(from: [f64; 3], to: [f64; 3]) -> Option<f32> {
    if from.iter().chain(to.iter()).any(|n| !n.is_finite()) {
        return None;
    }
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    let distance = dx.hypot(dz);
    if !(2.5..=32.0).contains(&distance) || (to[1] - from[1]).abs() > 1.0 {
        return None;
    }
    Some((-dx).atan2(dz).to_degrees() as f32)
}

/// Where a keyboard/stick direction points in world coordinates.
pub(super) fn direction(yaw: f32, left: f32, forward: f32) -> Option<[f64; 2]> {
    if !yaw.is_finite() || !left.is_finite() || !forward.is_finite() {
        return None;
    }
    let length = left.hypot(forward);
    if length < 0.1 {
        return None;
    }
    let (sin, cos) = yaw.to_radians().sin_cos();
    Some([
        f64::from((-sin * forward + cos * left) / length),
        f64::from((cos * forward + sin * left) / length),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follow_only_when_near_and_on_the_same_level() {
        assert_eq!(follow_yaw([0.0, 64.0, 0.0], [0.0, 64.0, 3.0]), Some(0.0));
        assert_eq!(follow_yaw([0.0, 64.0, 0.0], [3.0, 64.0, 0.0]), Some(-90.0));
        assert_eq!(follow_yaw([0.0, 64.0, 0.0], [0.0, 64.0, 2.0]), None);
        assert_eq!(follow_yaw([0.0, 64.0, 0.0], [0.0, 64.0, 33.0]), None);
        assert_eq!(follow_yaw([0.0, 64.0, 0.0], [0.0, 66.0, 3.0]), None);
        assert_eq!(follow_yaw([f64::NAN, 0.0, 0.0], [0.0; 3]), None);
    }

    #[test]
    fn move_direction_respects_yaw_and_refuses_invalid_or_zero_input() {
        assert_eq!(direction(0.0, 0.0, 1.0), Some([0.0, 1.0]));
        assert_eq!(direction(0.0, 1.0, 0.0), Some([1.0, 0.0]));
        assert_eq!(direction(0.0, 0.0, 0.0), None);
        assert_eq!(direction(f32::NAN, 0.0, 1.0), None);
    }
}

/// A reserved local prefix, never forwarded to the server on malformed input.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ChatCommand<'a> {
    Help,
    Mode { name: &'a str, action: &'a str },
    Send { name: &'a str, command: bool, text: &'a str },
    Invalid,
}

pub(crate) fn chat_command(line: &str) -> Option<ChatCommand<'_>> {
    let rest = line.strip_prefix("/starclone")?;
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    let rest = rest.trim();
    if rest.is_empty() || rest == "help" {
        return Some(ChatCommand::Help);
    }
    let mut words = rest.splitn(3, ' ');
    let name = words.next().unwrap_or("");
    let action = words.next().unwrap_or("");
    let tail = words.next().unwrap_or("").trim();
    Some(match action {
        "follow" | "mirror" | "stop" if !name.is_empty() && tail.is_empty() => ChatCommand::Mode { name, action },
        "say" | "cmd" if !name.is_empty() && !tail.is_empty() => ChatCommand::Send { name, command: action == "cmd", text: tail },
        _ => ChatCommand::Invalid,
    })
}

#[cfg(test)]
mod command_tests {
    use super::*;
    #[test]
    fn only_the_reserved_prefix_is_intercepted() {
        assert_eq!(chat_command("/clone 1 2 3"), None);
        assert_eq!(chat_command("/starcloneextra x"), None);
        assert_eq!(chat_command("/starclone"), Some(ChatCommand::Help));
        assert_eq!(chat_command("/starclone Bot follow"), Some(ChatCommand::Mode { name: "Bot", action: "follow" }));
        assert_eq!(chat_command("/starclone Bot say hello all"), Some(ChatCommand::Send { name: "Bot", command: false, text: "hello all" }));
        assert_eq!(chat_command("/starclone Bot cmd warp spawn"), Some(ChatCommand::Send { name: "Bot", command: true, text: "warp spawn" }));
        assert_eq!(chat_command("/starclone Bot say"), Some(ChatCommand::Invalid));
    }
}

/// Bounded same-height A*: at most 256 examined cells, never inventing terrain.
/// Returns the first cell of a route to within two blocks of the target.
pub(super) fn next_step(
    start: [i32; 2],
    goal: [i32; 2],
    mut walkable: impl FnMut([i32; 2]) -> bool,
) -> Option<[i32; 2]> {
    use std::collections::{BinaryHeap, HashMap};
    use std::cmp::Reverse;
    let distance = |p: [i32; 2]| (p[0] - goal[0]).abs() + (p[1] - goal[1]).abs();
    if distance(start) <= 2 { return None; }
    let mut open = BinaryHeap::new();
    let mut seen = HashMap::new();
    let mut parents = HashMap::new();
    seen.insert(start, 0i32);
    open.push(Reverse((distance(start), 0i32, start)));
    let mut examined = 0;
    while let Some(Reverse((_, cost, current))) = open.pop() {
        if seen.get(&current) != Some(&cost) { continue; }
        examined += 1;
        if examined > 256 { break; }
        if distance(current) <= 2 {
            let mut cell = current;
            while let Some(&parent) = parents.get(&cell) {
                if parent == start { return Some(cell); }
                cell = parent;
            }
            return None;
        }
        for [dx, dz] in [[1,0], [-1,0], [0,1], [0,-1]] {
            let next = [current[0] + dx, current[1] + dz];
            if (next[0] - start[0]).abs() > 16 || (next[1] - start[1]).abs() > 16 { continue; }
            let new_cost = cost + 1;
            if seen.get(&next).is_some_and(|&old| old <= new_cost) || !walkable(next) { continue; }
            seen.insert(next, new_cost);
            parents.insert(next, current);
            open.push(Reverse((new_cost + distance(next), new_cost, next)));
        }
    }
    None
}

#[cfg(test)]
mod path_tests {
    use super::next_step;
    #[test]
    fn routes_around_walls_and_stops_when_surrounded() {
        let wall = |p: [i32;2]| !(p[0] == 1 && (-1..=1).contains(&p[1]));
        assert!(matches!(next_step([0,0], [5,0], wall), Some([0,1]) | Some([0,-1])));
        assert_eq!(next_step([0,0], [5,0], |_| false), None);
        assert_eq!(next_step([0,0], [2,0], |_| true), None);
    }
    #[test]
    fn never_explores_unbounded_terrain() {
        let mut count = 0;
        assert_eq!(next_step([0,0], [1000,0], |_| { count += 1; true }), None);
        assert!(count < 1100);
    }
}

/// Short, non-sensitive reason a requested mode is not driving this clone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DriveStatus {
    #[default]
    Stopped,
    WaitingClone,
    WaitingLeader,
    LeaderNotVisible,
    LeaderMenu,
    TooFar,
    DifferentHeight,
    CloseEnough,
    NoPath,
    Blocked,
    Following,
    Mirroring,
}

/// Resolve an entity by its exact UUID first, or a single, server-listed matching name.
/// Never guess between two name matches; callers must additionally require the same route.
pub(crate) fn leader_entity<'a>(
    profile: u128,
    name: &str,
    entities: impl Iterator<Item = (i32, u128, Option<&'a str>)>,
) -> Option<i32> {
    let mut exact = None;
    let mut named = None;
    let mut ambiguous = false;
    for (id, uuid, listed_name) in entities {
        if uuid == profile { exact = Some(id); }
        if !name.is_empty() && listed_name.is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            if named.is_some() { ambiguous = true; }
            named = Some(id);
        }
    }
    exact.or_else(|| if ambiguous { None } else { named })
}

#[cfg(test)]
mod identity_tests {
    use super::leader_entity;
    #[test]
    fn only_unambiguous_listed_names_can_cover_a_proxy_uuid_change() {
        let entries = [(1, 20, Some("Leader")), (2, 30, Some("Other"))];
        assert_eq!(leader_entity(30, "Leader", entries.into_iter()), Some(2));
        assert_eq!(leader_entity(99, "leader", entries.into_iter()), Some(1));
        assert_eq!(leader_entity(99, "Leader", [(1, 20, Some("Leader")), (2, 21, Some("LEADER"))].into_iter()), None);
        assert_eq!(leader_entity(99, "Leader", [(1, 20, None)].into_iter()), None);
    }
}

/// Classify a collision box in a block column at an actual (possibly half-block) foot height.
/// Shapes whose center cannot support a player's footprint do not count as a floor.
pub(super) fn column_box(feet: f64, bounds: [f64; 6]) -> (bool, bool) {
    let [x0, y0, z0, x1, y1, z1] = bounds;
    let intersects = x0 < 0.8 && x1 > 0.2 && z0 < 0.8 && z1 > 0.2;
    if !intersects { return (false, false); }
    let obstruction = y1 > feet + 0.02 && y0 < feet + 1.8;
    let support = x0 <= 0.2 && x1 >= 0.8 && z0 <= 0.2 && z1 >= 0.8
        && (y1 - feet).abs() <= 0.08;
    (support, obstruction)
}

#[cfg(test)]
mod surface_tests {
    use super::column_box;
    #[test]
    fn slabs_are_floors_not_obstacles_at_their_actual_height() {
        assert_eq!(column_box(64.5, [0.0,64.0,0.0,1.0,64.5,1.0]), (true,false));
        assert_eq!(column_box(64.0, [0.0,63.0,0.0,1.0,64.0,1.0]), (true,false));
        assert_eq!(column_box(64.0, [0.0,64.0,0.0,1.0,64.5,1.0]), (false,true));
        assert_eq!(column_box(64.0, [0.4,63.0,0.4,0.6,64.0,0.6]), (false,false));
    }
}
