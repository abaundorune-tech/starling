//! Local, explicitly addressed messages to background accounts.

/// A reserved local prefix, never forwarded to the server on malformed input.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ChatCommand<'a> {
    Help,
    Send { name: &'a str, command: bool, text: &'a str },
    Bot { name: &'a str, text: &'a str },
    Mirror { name: &'a str },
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
        "say" | "cmd" if !name.is_empty() && !tail.is_empty() => ChatCommand::Send { name, command: action == "cmd", text: tail },
        "bot" if !name.is_empty() && !tail.is_empty() => ChatCommand::Bot { name, text: tail },
        "follow" if !name.is_empty() && tail.is_empty() => ChatCommand::Bot { name, text: "follow" },
        "mirror" if !name.is_empty() && tail.is_empty() => ChatCommand::Mirror { name },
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
        assert_eq!(chat_command("/starclone Bot bot goto 1 64 2"), Some(ChatCommand::Bot { name: "Bot", text: "goto 1 64 2" }));
        assert_eq!(chat_command("/starclone Bot follow"), Some(ChatCommand::Bot { name: "Bot", text: "follow" }));
        assert_eq!(chat_command("/starclone Bot mirror"), Some(ChatCommand::Mirror { name: "Bot" }));
        assert_eq!(chat_command("/starclone Bot say hello all"), Some(ChatCommand::Send { name: "Bot", command: false, text: "hello all" }));
        assert_eq!(chat_command("/starclone Bot cmd warp spawn"), Some(ChatCommand::Send { name: "Bot", command: true, text: "warp spawn" }));
        assert_eq!(chat_command("/starclone Bot say"), Some(ChatCommand::Invalid));
    }
}
