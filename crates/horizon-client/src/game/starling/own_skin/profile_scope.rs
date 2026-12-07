//! Pick metadata for one game without falling back to another account.

/// A background session's key is authoritative, even if its account was removed or lookup fails.
/// Only games without their own key use the process's selected profile.
pub(super) fn select<T>(
    key: Option<&str>,
    selected: impl FnOnce() -> T,
    specific: impl FnOnce(&str) -> T,
) -> T {
    match key {
        Some(key) => specific(key),
        None => selected(),
    }
}

#[cfg(test)]
mod tests {
    use super::select;

    #[test]
    fn background_session_uses_its_own_key_not_the_selected_profile() {
        let result = select(
            Some("helper"),
            || panic!("leader used"),
            |key| key.to_owned(),
        );
        assert_eq!(result, "helper");
    }

    #[test]
    fn missing_background_metadata_does_not_fall_back_to_leader() {
        let result: Option<&str> = select(Some("removed"), || panic!("leader used"), |_| None);
        assert_eq!(result, None);
    }

    #[test]
    fn ordinary_game_uses_the_selected_profile() {
        let result = select(None, || "leader", |_| panic!("background lookup"));
        assert_eq!(result, "leader");
    }
}
