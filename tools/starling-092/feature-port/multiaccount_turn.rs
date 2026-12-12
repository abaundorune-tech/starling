//! Isolation of thread-local UI, hook seat and options on one helper turn.
use std::path::PathBuf;
use sunrise_client::widgets;
use sunrise_gameplay_common::game::option_paths::OptionsTurn;

/// A key is a local profile identifier, never a filesystem path or credential.
pub(in crate::game) fn options_directory(key: &str) -> Option<String> {
    if let Some(name) = key.strip_prefix("offline:") {
        return starling_account::valid_offline_name(name).then(|| format!("offline_{name}"));
    }
    (!key.is_empty() && key.len() <= 256 && key.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| key.to_owned())
}

/// The helper's widgets stay with it; the caller's state comes back even on panic.
/// Use around *every* helper creation, tick, input and teardown, not only rendering.
pub(in crate::game) struct Turn<'a> {
    guest_widgets: &'a mut widgets::Saved,
    previous_widgets: Option<widgets::Saved>,
    previous_seat: usize,
    _options: OptionsTurn,
}
impl<'a> Turn<'a> {
    /// Seat zero belongs to the window player and cannot be used by a helper.
    pub(in crate::game) fn enter(
        guest_widgets: &'a mut widgets::Saved, options: PathBuf, seat: usize,
    ) -> Option<Self> {
        if seat == 0 { return None; }
        let previous_widgets = widgets::take();
        widgets::put(std::mem::take(guest_widgets));
        let previous_seat = sunrise_hooks::seat();
        let options = OptionsTurn::enter(options);
        sunrise_hooks::engine::set_seat(seat);
        Some(Self { guest_widgets, previous_widgets: Some(previous_widgets), previous_seat, _options: options })
    }
}
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.guest_widgets = widgets::take();
        if let Some(previous) = self.previous_widgets.take() { widgets::put(previous); }
        sunrise_hooks::engine::set_seat(self.previous_seat);
        // _options restores its previous thread-local path immediately after this method.
    }
}
