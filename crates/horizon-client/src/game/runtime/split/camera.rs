//! One bounded offscreen camera for the account currently inspected in the local dashboard.
use super::*;
use horizon_client::gfx::compositor::OffscreenPreview;

const SIZE: [u32; 2] = [320, 180];

pub(super) struct Camera {
    pub(super) key: String,
    picture: OffscreenPreview,
    /// Don't rebuild an unsupported renderer every event-loop turn.
    failed: bool,
}

impl helpers::Helpers {
    /// Never drop a real window renderer: preview_next is set only for our headless camera.
    pub(super) fn stop_camera(&mut self) {
        if let Some(camera) = self.camera.take() {
            self.with_game(&camera.key, |game| {
                if game.preview_next.take().is_some() {
                    if let Some(mut renderer) = game.renderer.take() {
                        renderer.wait_submissions();
                    }
                    game.preview_frame_ready = false;
                    game.streaming.mesh = false;
                    game.pending_uploads.clear();
                    game.clear_lod();
                }
            });
        }
    }

    /// Called around the background tick, on the event-loop thread. A renderer shares the
    /// visible window's device, but never its surface, input, connection or UI state.
    pub(super) fn sync_camera(
        &mut self,
        state: &mut super::super::multiaccount::State,
        window: Option<Arc<winit::window::Window>>,
        host_renderer: Option<&horizon_client::gfx::Renderer>,
        enabled: bool,
    ) {
        let desired = state.dashboard_key.clone().filter(|_| {
            enabled && window.is_some()
                && host_renderer.is_some_and(|r| !r.device_lost() && !r.detached)
        });
        if self.camera.as_ref().map(|c| &c.key) != desired.as_ref() {
            self.stop_camera();
            state.camera = None;
            state.camera_failed = None;
            if let Some(key) = desired {
                self.camera = Some(Camera { key, picture: OffscreenPreview::default(), failed: false });
            }
        }
        let Some(key) = self.camera.as_ref().map(|camera| camera.key.clone()) else { return };
        let Some(host_renderer) = host_renderer else { return };
        let Some(window) = window else { return };
        let ready = self.with_game(&key, |game| {
            game.window.is_none() && game.options.headless && game.player.is_some()
                && game.remote.is_some() && game.title.is_none() && game.pending_entry.is_none()
                && game.pack_reload.is_none() && !game.pending_pack_reload
        }).unwrap_or(false);
        if !ready {
            self.stop_camera();
            state.camera = None;
            state.camera_failed = None;
            return;
        }
        let compatible = self.with_game(&key, |game| {
            game.renderer.as_ref().is_none_or(|r| r.shares_device_with(host_renderer))
        }).unwrap_or(false);
        if !compatible {
            self.stop_camera();
            state.camera = None;
            state.camera_failed = None;
            return;
        }
        let exists = self.with_game(&key, |game| game.preview_next.is_some()).unwrap_or(false);
        if !exists && !self.camera.as_ref().is_some_and(|c| c.failed) {
            let result = self.with_game(&key, |game| -> Result<()> {
                if game.renderer.is_some() { return Err("account renderer already in use".into()); }
                let parts = super::super::RendererParts::new(
                    window, true, &game.pack, &game.gui, game.gui.atlas.pixels(), None,
                    game.settings.horizon.api, game.settings.horizon.translucent_batching,
                    &game.settings.horizon, super::super::shader_packs::picked_pack_shape(&game.settings),
                    host_renderer.display_reading(),
                ).preview_size(SIZE);
                let (mut renderer, _) = parts.build(Some(host_renderer), None)?;
                super::super::finish_renderer(
                    &mut renderer, &game.pack, &game.gui,
                    (game.settings.file.int("textureFiltering"), game.settings.file.int("maxAnisotropyBit")),
                    (false, game.settings.horizon.present_mode),
                )?;
                game.adopt_renderer(renderer);
                game.world_renderer_ready = true;
                game.preview_next = Some(Instant::now());
                game.preview_frame_ready = false;
                Ok(())
            });
            if let Some(Err(error)) = result {
                log::warn!("Starling: account camera could not start: {error}");
                if let Some(camera) = &mut self.camera { camera.failed = true; }
                state.camera_failed = Some(key.clone());
            }
        }
        let Some(mut camera) = self.camera.take() else { return };
        self.with_game(&key, |game| {
            if std::mem::take(&mut game.preview_frame_ready)
                && let Some(renderer) = &mut game.renderer
            {
                renderer.capture_preview(&mut camera.picture);
            }
        });
        state.camera = camera.picture.picture_for(host_renderer).map(|picture| (key, picture));
        self.camera = Some(camera);
    }
}

impl Split<'_> {
    /// The display may belong to a helper after a window handoff. Lend its renderer only
    /// between event-loop turns and restore it immediately; the surface is never released.
    pub(super) fn sync_dashboard_camera(&mut self) {
        if let Some(visible) = self.visible.clone() {
            let borrowed = self.helpers.with_game(&visible, |game| {
                let enabled = game.local_multiaccount_card_open() && game.window.is_some()
                    && game.pack_reload.is_none() && !game.pending_pack_reload && !game.options.headless;
                (game.window.clone(), game.renderer.take(), enabled)
            });
            let Some((window, renderer, enabled)) = borrowed else {
                self.helpers.stop_camera();
                self.host.multiaccount.camera = None;
                return;
            };
            self.helpers.sync_camera(&mut self.host.multiaccount, window, renderer.as_ref(), enabled);
            self.helpers.with_game(&visible, |game| game.renderer = renderer);
        } else {
            let enabled = self.host.local_multiaccount_card_open() && !self.host.options.headless
                && self.host.pack_reload.is_none() && !self.host.pending_pack_reload;
            self.helpers.sync_camera(
                &mut self.host.multiaccount, self.host.window.clone(), self.host.renderer.as_ref(), enabled,
            );
        }
    }
}
