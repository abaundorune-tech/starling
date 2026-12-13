//! Transactional preparation for transferring the native window between accounts.
//!
//! This only builds the destination renderer; it does not switch the event loop,
//! mutate either account or expose the UI. The caller owns the old renderer and
//! must terminate the affected session if restoring its surface also fails.
use crate::game::ClientGame;
use std::sync::Arc;
use sunrise_client::gfx::{Renderer, RendererDevice};
use winit::window::Window;

pub(in crate::game) struct Failure {
    pub prepare: Box<dyn std::error::Error>,
    pub restore: Option<Box<dyn std::error::Error>>,
}

pub(in crate::game) fn prepare(
    old: &mut Renderer,
    target: &ClientGame<'_>,
    window: Arc<Window>,
) -> Result<Box<Renderer>, Failure> {
    if old.detached {
        return Err(Failure { prepare: "the window surface is unavailable".into(), restore: None });
    }
    old.release_surface();
    let result = super::loading_window::build_renderer(
        window, false, &target.client.client_pack, &target.client.gui,
        RendererDevice::Reuse(old), None,
        target.client.settings.sunrise.api,
        target.client.settings.sunrise.translucent_batching,
        target.effective_vsync(), &target.client.settings.sunrise,
        target.picked_pack_shape(), old.display_reading(),
        target.client.settings.texture_atlas_settings(),
    ).and_then(|(renderer, shaders)| {
        shaders?;
        Ok(Box::new(renderer))
    });
    match result {
        Ok(renderer) => Ok(renderer),
        Err(prepare) => Err(Failure { prepare, restore: old.recreate_surface().err() }),
    }
}
