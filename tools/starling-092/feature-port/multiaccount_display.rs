//! Transfer the sole window and renderer between the host and a live helper.
//! Callers must recover the host window before removing a visible helper.
use super::{
    headless::BackgroundStepper,
    multiaccount_manager::Manager,
    multiaccount_renderer,
    multiaccount_session::GameSession,
    multiaccount_shared::with_shared,
};
use crate::game::ClientGame;
use std::time::Instant;
use winit::{application::ApplicationHandler, event::WindowEvent, event_loop::ActiveEventLoop};

/// A background turn may have disabled meshing. Re-enable it *before* the
/// new renderer invalidates and marks all loaded world sections for rebuilding.
fn adopt_window_renderer(game: &mut ClientGame<'_>, renderer: Box<sunrise_client::gfx::Renderer>) {
    game.client.streaming.mesh = true;
    game.adopt_renderer(renderer);
    game.client.world_renderer_ready = true;
}

pub(in crate::game) struct Display {
    visible: Option<String>,
    host_stepper: Option<BackgroundStepper>,
    host_pack: Option<(u64, usize)>,
    host_stopped: bool,
}
impl Default for Display {
    fn default() -> Self { Self { visible: None, host_stepper: None, host_pack: None, host_stopped: false } }
}
impl Display {
    pub(in crate::game) fn visible(&self) -> Option<&str> { self.visible.as_deref() }

    pub(in crate::game) fn host_compatible(&self, host: &ClientGame<'_>) -> bool {
        self.host_pack == Some((host.client.client_pack.render.generation,
            std::sync::Arc::as_ptr(&host.client.client_pack.render) as usize))
    }

    /// Temporarily lend the group state to the selected account while delivering a local event.
    pub(in crate::game) fn with_visible<'a, T>(
        &self, host: &mut ClientGame<'a>, manager: &mut Manager<GameSession<'a>>,
        operation: impl FnOnce(&mut ClientGame<'a>) -> T,
    ) -> Option<T> {
        let key = self.visible.as_deref()?;
        manager.with_session(key, |session| session.with_game(|game| {
            with_shared(&mut host.client.multiaccount, game, |g| &mut g.client.multiaccount, operation)
        })).flatten()
    }

    /// Restore the host before showing a different helper. The old renderer is
    /// retained until the destination is built; failures attempt surface recovery.
    pub(in crate::game) fn show<'a>(
        &mut self, host: &mut ClientGame<'a>, manager: &mut Manager<GameSession<'a>>,
        key: Option<&str>, event_loop: &ActiveEventLoop,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.visible.as_deref() == key { return Ok(()); }
        manager.clear_mirrors();
        self.show_host(host, manager, event_loop)?;
        let Some(key) = key else { return Ok(()); };
        if host.common.options.headless || host.client.pack_reload.0.is_some() || host.client.pending_pack_reload
            || !host.client.server_packs.0.active.is_empty()
        {
            return Err("host window is not available".into());
        }
        let window = host.client.window.0.clone().ok_or("missing host window")?;
        let mut old = host.client.renderer.0.take().ok_or("missing host renderer")?;
        let prepared = manager.with_session(key, |session| session.with_game(|target| {
            let ready = target.client.window.0.is_none() && target.client.renderer.0.is_none()
                && target.client.title.0.is_none() && target.common.player.is_some()
                && target.client.remote.as_ref().is_some_and(|r| r.logged_in && r.joined)
                && target.client.pack_reload.0.is_none() && !target.client.pending_pack_reload
                && target.client.server_packs.0.active.is_empty()
                && super::multiaccount_pack_compat::same(
                    &host.client.client_pack.render, &host.common.pack.source, &host.common.pack.data_source,
                    &target.client.client_pack.render, &target.common.pack.source, &target.common.pack.data_source,
                );
            ready.then(|| multiaccount_renderer::prepare(&mut old, target, window.clone()))
        }).flatten()).flatten();
        let renderer = match prepared {
            Some(Ok(renderer)) => renderer,
            Some(Err(failure)) => {
                host.client.renderer.0 = Some(old);
                if let Some(error) = failure.restore { event_loop.exit(); return Err(error); }
                return Err(failure.prepare);
            }
            None => { host.client.renderer.0 = Some(old); return Err("helper not ready".into()); }
        };
        host.clear_device_keys();
        host.capture(false);
        host.client.window.0 = None;
        host.client.multiaccount_background = true;
        host.common.options.headless = true;
        host.common.options.offscreen = true;
        self.host_stepper = Some(BackgroundStepper::new(host, Instant::now()));
        self.host_stopped = false;
        let attached = manager.with_session(key, |session| {
            let attached = session.with_game(|target| {
                std::mem::swap(&mut host.client.audio.0, &mut target.client.audio.0);
                target.client.window.0 = Some(window.clone());
                target.client.focused = host.client.focused;
                target.client.multiaccount_background = false;
                target.common.options.headless = false;
                target.common.options.offscreen = false;
                adopt_window_renderer(target, renderer);
                target.apply_settings();
                if target.client.screen == super::Screen::Playing && !target.dialog_open() {
                    target.capture_loaded_world();
                }
                target.window_event(event_loop, window.id(), WindowEvent::Resized(window.inner_size()));
                window.request_redraw();
            }).is_some();
            if attached { session.set_visible(true, Instant::now()); }
            attached
        }).unwrap_or(false);
        if !attached {
            // The session cannot disappear during this same single-threaded turn.
            // Failing closed avoids continuing with two owners of a surface.
            event_loop.exit();
            return Err("helper disappeared during window transfer".into());
        }
        self.visible = Some(key.to_owned());
        self.host_pack = Some((host.client.client_pack.render.generation,
            std::sync::Arc::as_ptr(&host.client.client_pack.render) as usize));
        Ok(())
    }

    pub(in crate::game) fn show_host<'a>(
        &mut self, host: &mut ClientGame<'a>, manager: &mut Manager<GameSession<'a>>,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Some(key) = self.visible.clone() else { return Ok(()); };
        manager.clear_mirrors();
        let (mut old, window) = manager.with_session(&key, |session| session.with_game(|game| {
            let window = game.client.window.0.clone()?;
            let renderer = game.client.renderer.0.take()?;
            Some((renderer, window))
        }).flatten()).flatten().ok_or("visible helper disappeared")?;
        let renderer = match multiaccount_renderer::prepare(&mut old, host, window.clone()) {
            Ok(renderer) => renderer,
            Err(failure) => {
                let restored = manager.with_session(&key, |session| session.with_game(|game| {
                    game.client.renderer.0 = Some(old);
                })).flatten().is_some();
                if !restored { event_loop.exit(); return Err("visible helper disappeared".into()); }
                if let Some(error) = failure.restore { event_loop.exit(); return Err(error); }
                return Err(failure.prepare);
            }
        };
        let detached = manager.with_session(&key, |session| {
            let detached = session.with_game(|game| {
                host.client.focused = game.client.focused;
                game.clear_device_keys();
                game.capture(false);
                game.client.window.0 = None;
                game.client.multiaccount_background = true;
                game.common.options.headless = true;
                game.common.options.offscreen = true;
                std::mem::swap(&mut host.client.audio.0, &mut game.client.audio.0);
            }).is_some();
            if detached { session.set_visible(false, Instant::now()); }
            detached
        }).unwrap_or(false);
        if !detached { event_loop.exit(); return Err("visible helper disappeared".into()); }
        host.client.window.0 = Some(window.clone());
        host.client.multiaccount_background = false;
        host.common.options.headless = false;
        host.common.options.offscreen = false;
        adopt_window_renderer(host, renderer);
        host.apply_settings();
        if host.client.screen == super::Screen::Playing && !host.dialog_open() {
            host.capture_loaded_world();
        }
        host.window_event(event_loop, window.id(), WindowEvent::Resized(window.inner_size()));
        self.visible = None;
        self.host_stepper = None;
        self.host_pack = None;
        self.host_stopped = false;
        window.request_redraw();
        Ok(())
    }

    pub(in crate::game) fn step_host(&mut self, host: &mut ClientGame<'_>, now: Instant) -> Option<Instant> {
        if self.host_stopped { return None; }
        let next = self.host_stepper.as_mut()?.step(host, now);
        if next.is_none() { self.host_stopped = true; }
        next
    }
}
