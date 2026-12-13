//! A single small, world-only camera on the selected helper's own game.
//! This integration remains experimental and must not be shipped yet.
use super::{
    multiaccount_manager::Manager,
    multiaccount_session::GameSession,
    multiaccount_state::State,
};
use std::{sync::Arc, time::Instant};
use sunrise_client::gfx::{Renderer, RendererDevice, compositor::OffscreenPreview};
use winit::window::Window;

const SIZE: [u32; 2] = [320, 180];

pub(in crate::game) struct Camera {
    key: String,
    preview: OffscreenPreview,
    failed: bool,
}

/// Drain only an explicitly camera-owned renderer, never a window renderer.
/// Also called by session teardown when a camera game disconnects on its own.
pub(in crate::game) fn stop_game(game: &mut crate::game::ClientGame<'_>) {
    if game.client.multiaccount_preview_next.take().is_some() {
        if let Some(mut renderer) = game.client.renderer.0.take() { renderer.wait_submissions(); }
        game.client.multiaccount_preview_frame_ready = false;
        game.client.streaming.mesh = false;
        game.client.pending_uploads.0.clear();
        game.clear_lod();
    }
}

/// Tear down only a renderer explicitly owned by this camera, never a window renderer.
pub(in crate::game) fn stop<'a>(camera: &mut Option<Camera>, manager: &mut Manager<GameSession<'a>>, state: &mut State) {
    if let Some(camera) = camera.take() {
        manager.with_session(&camera.key, |session| session.with_game(|game| stop_game(game)));
    }
    state.camera = None;
    state.camera_failed = None;
}

/// Called only between event-loop turns, while the window renderer is lent, not destroyed.
pub(in crate::game) fn sync<'a>(
    camera: &mut Option<Camera>, manager: &mut Manager<GameSession<'a>>, state: &mut State,
    window: Option<Arc<Window>>, renderer: Option<&Renderer>, enabled: bool, visible: Option<&str>,
) {
    let desired = state.dashboard_key.clone().filter(|key| {
        enabled && visible != Some(key.as_str()) && window.is_some()
            && renderer.is_some_and(|r| !r.device_lost() && !r.detached)
    });
    if camera.as_ref().map(|c| &c.key) != desired.as_ref() {
        stop(camera, manager, state);
        if let Some(key) = desired {
            *camera = Some(Camera { key, preview: OffscreenPreview::default(), failed: false });
        }
    }
    let Some(key) = camera.as_ref().map(|c| c.key.clone()) else { return };
    let (Some(window), Some(host_renderer)) = (window, renderer) else { return };
    let ready = manager.with_session(&key, |session| session.with_game(|game| {
        game.client.window.0.is_none() && game.common.options.headless && game.common.player.is_some()
            && game.client.remote.as_ref().is_some_and(|r| r.logged_in && r.joined)
            && game.client.title.0.is_none() && game.client.pending_entry.0.is_none()
            && game.client.pack_reload.0.is_none() && !game.client.pending_pack_reload
            && game.client.server_packs.0.active.is_empty()
    })).flatten().unwrap_or(false);
    if !ready {
        stop(camera, manager, state);
        return;
    }
    let compatible = manager.with_session(&key, |session| session.with_game(|game| {
        game.client.renderer.0.as_ref().is_none_or(|r| r.shares_device_with(host_renderer))
    })).flatten().unwrap_or(false);
    if !compatible { stop(camera, manager, state); return; }
    let exists = manager.with_session(&key, |session| session.with_game(|game|
        game.client.multiaccount_preview_next.is_some()
    )).flatten().unwrap_or(false);
    if !exists && !camera.as_ref().is_some_and(|c| c.failed) {
        let result = manager.with_session(&key, |session| session.with_game(|game| -> Result<(), Box<dyn std::error::Error>> {
            if game.client.renderer.0.is_some() { return Err("account renderer already in use".into()); }
            let parts = super::loading_window::RendererParts::new(
                window, true, &game.client.client_pack, &game.client.gui,
                game.client.gui.atlas.pixels(), None, game.client.settings.sunrise.api,
                game.client.settings.sunrise.translucent_batching, &game.client.settings.sunrise,
                game.picked_pack_shape(), host_renderer.display_reading(),
            );
            let (mut renderer, _) = parts.build(RendererDevice::ReusePreview(host_renderer, SIZE), Some(&game.client.gui.atlas))?;
            super::loading_window::finish_renderer(
                &mut renderer, &game.client.client_pack, &game.client.gui,
                game.client.settings.texture_atlas_settings(), (false, game.client.settings.sunrise.present_mode),
            )?.map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
            game.adopt_renderer(Box::new(renderer));
            game.client.world_renderer_ready = true;
            game.client.multiaccount_preview_next = Some(Instant::now());
            game.client.multiaccount_preview_frame_ready = false;
            Ok(())
        })).flatten();
        if !matches!(result, Some(Ok(()))) {
            if let Some(Err(error)) = result { log::warn!("Starling: account camera could not start: {error}"); }
            if let Some(camera) = camera.as_mut() { camera.failed = true; }
            state.camera_failed = Some(key.clone());
        }
    }
    let Some(current) = camera.as_mut() else { return };
    manager.with_session(&key, |session| session.with_game(|game| {
        if std::mem::take(&mut game.client.multiaccount_preview_frame_ready)
            && let Some(renderer) = &mut game.client.renderer.0
        { renderer.capture_preview(&mut current.preview); }
    }));
    state.camera = current.preview.picture_for(host_renderer).map(|picture| (key, picture));
}
