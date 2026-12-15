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
