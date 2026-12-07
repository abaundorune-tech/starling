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
