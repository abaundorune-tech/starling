//! Transfer the native window between the leader and an already connected background game.
use super::*;
use horizon_client::gfx::Renderer;
use winit::window::Window;

/// Build for the destination's own pack and GUI, sharing only the old device. On failure the
/// old renderer keeps ownership of its resources and attempts to reattach its surface.
fn prepare_renderer(
    old: &mut Renderer,
    target: &Game<'_>,
    window: Arc<Window>,
) -> std::result::Result<Renderer, renderer_handoff::Failure<Box<dyn std::error::Error>>> {
    if old.detached {
        return Err(renderer_handoff::Failure {
            prepare: "the window is not currently available".into(),
            restore: None,
        });
    }
    renderer_handoff::prepare(
        old,
        |old| old.release_surface(),
        |old| {
            build_renderer(
                window,
                false,
                &target.pack,
                &target.gui,
                Some(old),
                None,
                target.settings.horizon.api,
                target.settings.horizon.translucent_batching,
                target.settings.vsync,
                &target.settings.horizon,
                super::super::shader_packs::picked_pack_shape(&target.settings),
                old.display_reading(),
                (
                    target.settings.file.int("textureFiltering"),
                    target.settings.file.int("maxAnisotropyBit"),
                ),
            )
        },
        |old| old.recreate_surface(),
    )
}

impl Split<'_> {
    /// Relay local task feedback from headless sessions to the account with the window.
    pub(super) fn flush_baritone_reports(&mut self) {
        let mut reports = self.helpers.take_baritone_reports();
        if self.host.window.is_none() {
            let name = self.host.player_display_name().plain();
            reports.extend(self.host.take_baritone_reports().into_iter().map(|text| (name.clone(), text)));
        }
        for (name, text) in reports {
            let line = horizon_client::text::Text::translate(
                "starling.baritone.report_from", &[horizon_client::text::Text::literal(name), text],
            );
            if self.visible.is_some() {
                self.with_visible(|game| game.chat_line(line));
            } else {
                self.host.chat_line(line);
            }
        }
    }

    /// Run a window event in the selected helper's seat and transfer the local menu state
    /// temporarily; the leader serial remains the owner of every queued command.
    pub(super) fn with_visible<T>(
        &mut self,
        operation: impl FnOnce(&mut Game<'static>) -> T,
    ) -> Option<T> {
        let key = self.visible.as_deref()?;
        let (host, helpers) = (&mut self.host, &mut self.helpers);
        helpers.with_game(key, |game| {
            super::shared_turn::with_shared(
                &mut host.multiaccount,
                game,
                |game| &mut game.multiaccount,
                operation,
            )
        })
    }

    pub(super) fn show_helper(&mut self, key: &str, event_loop: &ActiveEventLoop) -> Result<()> {
        self.helpers.stop_camera();
        self.host.multiaccount.camera = None;
        if self.visible.is_some()
            || !self.surfaces.is_empty()
            || self.offscreen
            || self.host.options.headless
        {
            return Err("the window cannot be transferred in this mode".into());
        }
        let window = self.host.window.clone().ok_or("no window")?;
        let ready = self
            .helpers
            .with_game(key, |game| {
                game.title.is_none()
                    && game.remote.is_some()
                    && game.renderer.is_none()
                    && game.window.is_none()
                    && game.pack_reload.is_none()
                    && !game.pending_pack_reload
                    && self.host.pack_reload.is_none()
                    && !self.host.pending_pack_reload
            })
            .unwrap_or(false);
        if !ready {
            return Err("the selected account is not ready".into());
        }
        let mut old = self.host.renderer.take().ok_or("no renderer")?;
        let renderer = match self
            .helpers
            .with_game(key, |game| prepare_renderer(&mut old, game, window.clone()))
        {
            Some(Ok(renderer)) => renderer,
            Some(Err(failure)) => {
                self.host.renderer = Some(old);
                if let Some(error) = failure.restore {
                    self.helpers.disconnect_all();
                    event_loop.exit();
                    return Err(error);
                }
                return Err(failure.prepare);
            }
            None => {
                self.host.renderer = Some(old);
                return Err("the selected account disappeared".into());
            }
        };
        self.host.release_keyboard_mouse();
        self.host.pad_handoff(event_loop);
        self.host.window = None;
        self.host.multiaccount_background = true;
        self.host.options.headless = true;
        self.host.options.offscreen = true;
        self.host.options.paced_by_split = true;
        self.host_clock = super::super::headless::HeadlessLoop::new(Instant::now());
        let host = &mut self.host;
        self.helpers
            .with_game(key, |game| {
                std::mem::swap(&mut host.audio, &mut game.audio);
                game.window = Some(window.clone());
                game.focused = host.focused;
                game.focus_lost = host.focus_lost;
                game.options.headless = false;
                game.options.offscreen = false;
                game.options.paced_by_split = false;
                game.keyboard_mouse = true;
                game.pad.feed = None;
                game.adopt_renderer(renderer);
                game.world_renderer_ready = true;
                game.apply_settings();
                if !game.screen_over_playing() {
                    game.capture_loaded_world();
                }
                game.window_event(
                    event_loop,
                    window.id(),
                    WindowEvent::Resized(window.inner_size()),
                );
                window.request_redraw();
            })
            .ok_or("the selected account disappeared")?;
        self.visible = Some(key.to_owned());
        Ok(())
    }

    /// Show an account without changing the group's designated leader.
    pub(super) fn show_account(
        &mut self,
        key: Option<&str>,
        event_loop: &ActiveEventLoop,
    ) -> Result<()> {
        if self.visible.as_deref() == key {
            return Ok(());
        }
        self.helpers.stop_all_mirrors();
        self.show_host(event_loop)?;
        if let Some(key) = key {
            self.show_helper(key, event_loop)?;
        }
        Ok(())
    }

    /// The process host owns the window when no helper is displayed; it is not necessarily
    /// the account designated as leader.
    pub(super) fn show_host(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        self.helpers.stop_camera();
        self.host.multiaccount.camera = None;
        let Some(key) = self.visible.clone() else {
            return Ok(());
        };
        self.helpers.stop_all_mirrors();
        let (mut old, window) = self
            .helpers
            .with_game(&key, |game| {
                let window = game.window.clone().ok_or("no visible window")?;
                let old = game.renderer.take().ok_or("no visible renderer")?;
                Ok::<_, Box<dyn std::error::Error>>((old, window))
            })
            .ok_or("the visible account disappeared")??;
        let renderer = match prepare_renderer(&mut old, &self.host, window.clone()) {
            Ok(renderer) => renderer,
            Err(failure) => {
                self.helpers
                    .with_game(&key, |game| game.renderer = Some(old));
                if let Some(error) = failure.restore {
                    self.helpers.disconnect_all();
                    event_loop.exit();
                    return Err(error);
                }
                return Err(failure.prepare);
            }
        };
        let host = &mut self.host;
        self.helpers
            .with_game(&key, |game| {
                host.focused = game.focused;
                host.focus_lost = game.focus_lost;
                game.release_keyboard_mouse();
                game.pad_handoff(event_loop);
                game.window = None;
                game.options.headless = true;
                game.options.offscreen = true;
                game.options.paced_by_split = true;
                game.pad.feed = Some(horizon_client::gamepad::PadState::default());
                std::mem::swap(&mut host.audio, &mut game.audio);
            })
            .ok_or("the visible account disappeared")?;
        self.host.window = Some(window.clone());
        self.host.multiaccount_background = false;
        self.host.options.headless = false;
        self.host.options.offscreen = false;
        self.host.options.paced_by_split = false;
        self.host.keyboard_mouse = true;
        self.host.pad.feed = None;
        self.host.adopt_renderer(renderer);
        self.host.world_renderer_ready = true;
        self.host.apply_settings();
        if !self.host.screen_over_playing() {
            self.host.capture_loaded_world();
        }
        self.host.window_event(
            event_loop,
            window.id(),
            WindowEvent::Resized(window.inner_size()),
        );
        self.visible = None;
        window.request_redraw();
        Ok(())
    }
}
