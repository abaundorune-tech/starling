//! Per-session thread-local context while a background game runs on the window thread.
use super::*;

/// Restores the previous game's widgets, options path and hook seat on every exit path,
/// including unwinding. The background game's changed widgets remain with that game.
pub(super) struct Turn<'a> {
    guest_widgets: &'a mut widgets::Saved,
    previous_widgets: Option<widgets::Saved>,
    previous_options: Option<PathBuf>,
    previous_seat: usize,
}

impl<'a> Turn<'a> {
    pub(super) fn enter(
        guest_widgets: &'a mut widgets::Saved,
        options: PathBuf,
        seat: usize,
    ) -> Self {
        let previous_widgets = widgets::take();
        widgets::put(std::mem::take(guest_widgets));
        let previous_options = OPTIONS.with_borrow(Clone::clone);
        let previous_seat = horizon_hooks::seat();
        OPTIONS.set(Some(options));
        horizon_hooks::engine::set_seat(seat);
        Self {
            guest_widgets,
            previous_widgets: Some(previous_widgets),
            previous_options,
            previous_seat,
        }
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.guest_widgets = widgets::take();
        if let Some(previous_widgets) = self.previous_widgets.take() {
            widgets::put(previous_widgets);
        }
        OPTIONS.set(self.previous_options.take());
        horizon_hooks::engine::set_seat(self.previous_seat);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_turns_keep_each_players_widgets_and_restore_seat() {
        let original = widgets::take();
        let old_options = OPTIONS.with_borrow(Clone::clone);
        let old_seat = horizon_hooks::seat();
        OPTIONS.set(None);
        horizon_hooks::engine::set_seat(0);
        widgets::record("leader", [0.0, 0.0, 10.0, 10.0], true);
        widgets::end_frame(1);
        let mut first = widgets::Saved::default();
        let mut second = widgets::Saved::default();
        {
            let _first = Turn::enter(&mut first, "first".into(), 1);
            widgets::record("first", [0.0, 0.0, 10.0, 10.0], true);
            widgets::end_frame(1);
            {
                let _second = Turn::enter(&mut second, "second".into(), 2);
                widgets::record("second", [0.0, 0.0, 10.0, 10.0], true);
                widgets::end_frame(1);
                assert_eq!(horizon_hooks::seat(), 2);
            }
            assert_eq!(horizon_hooks::seat(), 1);
            assert_eq!(OPTIONS.with_borrow(Clone::clone), Some("first".into()));
            assert_eq!(widgets::last()[0].label, "first");
        }
        assert_eq!(horizon_hooks::seat(), 0);
        assert_eq!(OPTIONS.with_borrow(Clone::clone), None);
        assert_eq!(widgets::last()[0].label, "leader");
        {
            let _second = Turn::enter(&mut second, "second".into(), 2);
            assert_eq!(widgets::last()[0].label, "second");
        }
        let _ = widgets::take();
        widgets::put(original);
        OPTIONS.set(old_options);
        horizon_hooks::engine::set_seat(old_seat);
    }

    #[test]
    fn panic_restores_the_previous_game_context() {
        let original = widgets::take();
        let old_options = OPTIONS.with_borrow(Clone::clone);
        let old_seat = horizon_hooks::seat();
        OPTIONS.set(Some("leader".into()));
        horizon_hooks::engine::set_seat(3);
        widgets::record("leader", [0.0, 0.0, 10.0, 10.0], true);
        widgets::end_frame(1);
        let mut helper = widgets::Saved::default();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _helper = Turn::enter(&mut helper, "helper".into(), 4);
            widgets::record("helper", [0.0, 0.0, 10.0, 10.0], true);
            widgets::end_frame(1);
            panic!("simulated failure");
        }));
        assert!(result.is_err());
        assert_eq!(OPTIONS.with_borrow(Clone::clone), Some("leader".into()));
        assert_eq!(horizon_hooks::seat(), 3);
        assert_eq!(widgets::last()[0].label, "leader");
        {
            let _helper = Turn::enter(&mut helper, "helper".into(), 4);
            assert_eq!(widgets::last()[0].label, "helper");
        }
        let _ = widgets::take();
        widgets::put(original);
        OPTIONS.set(old_options);
        horizon_hooks::engine::set_seat(old_seat);
    }
}
