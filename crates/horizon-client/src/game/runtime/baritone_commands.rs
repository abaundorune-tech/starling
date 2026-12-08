//! Parser for local per-account automation commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Help,
    Status,
    Stop,
    /// Name is resolved to a tracked UUID; omitted name means the local issuer for clone commands.
    Follow(Option<String>),
    /// Resolved locally at the command origin, never parsed from server chat.
    FollowTarget { uuid: u128, name: String },
    /// Only Split can mirror the visible local account's movement.
    MirrorTarget { uuid: u128 },
    Goto([i32; 3]),
    Mine { block: String, count: u8 },
    Invalid,
}

/// All `#` lines are local, including misspellings; they must never leak into server chat.
pub(super) fn parse(line: &str) -> Option<Command> {
    let words: Vec<_> = line.strip_prefix('#')?.split_whitespace().collect();
    Some(match words.as_slice() {
        [] | ["help"] | ["baritone"] => Command::Help,
        ["status"] => Command::Status,
        ["stop"] | ["cancel"] => Command::Stop,
        ["follow"] => Command::Follow(None),
        ["follow", name] if valid_player_name(name) => Command::Follow(Some((*name).to_owned())),
        ["goto", x, y, z] => {
            let p = [x.parse::<i32>(), y.parse::<i32>(), z.parse::<i32>()];
            match p {
                [Ok(x), Ok(y), Ok(z)] if x.abs_diff(0) <= 30_000_000 && z.abs_diff(0) <= 30_000_000 && (-2048..=2048).contains(&y) => Command::Goto([x, y, z]),
                _ => Command::Invalid,
            }
        }
        ["mine", block] | ["mine", block, "1"] if block_id(block) => Command::Mine { block: canonical(block), count: 1 },
        ["mine", block, count] if block_id(block) => match count.parse::<u8>() {
            Ok(count @ 1..=32) => Command::Mine { block: canonical(block), count },
            _ => Command::Invalid,
        },
        _ => Command::Invalid,
    })
}

fn valid_player_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 16 && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn block_id(id: &str) -> bool {
    let mut parts = id.split(':');
    let first = parts.next().unwrap_or("");
    let second = parts.next();
    let valid = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-' | b'.' | b'/'));
    valid(first) && second.is_none_or(valid) && parts.next().is_none() && id.len() <= 128
}
fn canonical(id: &str) -> String {
    if id.contains(':') { id.to_owned() } else { format!("minecraft:{id}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands_are_local_and_validated() {
        assert_eq!(parse("hello"), None);
        assert_eq!(parse("#goto -5 64 8"), Some(Command::Goto([-5, 64, 8])));
        assert_eq!(parse("#goto 30000001 1 0"), Some(Command::Invalid));
        assert_eq!(parse("#goto NaN 1 0"), Some(Command::Invalid));
        assert_eq!(parse("#mine stone 2"), Some(Command::Mine { block: "minecraft:stone".into(), count: 2 }));
        assert_eq!(parse("#mine stone 33"), Some(Command::Invalid));
        assert_eq!(parse("#mine stone:bad:name"), Some(Command::Invalid));
        assert_eq!(parse("#follow player"), Some(Command::Follow(Some("player".into()))));
        assert_eq!(parse("#follow"), Some(Command::Follow(None)));
        assert_eq!(parse("#follow bad/name"), Some(Command::Invalid));
        assert_eq!(parse("#mirror"), Some(Command::Invalid));
    }
}
