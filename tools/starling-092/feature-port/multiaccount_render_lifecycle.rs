//! Window handoffs and offscreen cameras share a game's chunk streaming state.
use crate::game::ClientGame;
use sunrise_client::gfx::Renderer;

/// A headless tick can disable mesh generation. Re-enable it before the
/// renderer invalidates and rebuilds the world's already loaded sections.
pub(super) fn adopt(game: &mut ClientGame<'_>, renderer: Box<Renderer>) {
    game.client.streaming.mesh = true;
    game.adopt_renderer(renderer);
    game.client.world_renderer_ready = true;
}

/// Called only after a successful handoff. Until then the old renderer and
/// its uploads have to stay available if restoring the old window is needed.
pub(super) fn detached(game: &mut ClientGame<'_>) {
    debug_assert!(game.client.renderer.0.is_none() && game.client.window.0.is_none());
    game.client.streaming.mesh = false;
    game.client.world_renderer_ready = false;
    game.client.pending_uploads.0.clear();
    game.clear_lod();
}

/// A late camera close may arrive after the game has taken the window.
/// Never remove that renderer or touch its uploads.
pub(super) fn stop_preview(game: &mut ClientGame<'_>) {
    if game.client.multiaccount_preview_next.take().is_none() {
        return;
    }
    game.client.multiaccount_preview_frame_ready = false;
    if game.client.window.0.is_some() || !game.common.options.headless {
        return;
    }
    if let Some(mut renderer) = game.client.renderer.0.take() {
        renderer.wait_submissions();
    }
    detached(game);
}
