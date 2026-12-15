//! Run the actual account render transitions with a small instrumented game.
//! No window, driver, network connection or player data is used.
extern crate self as sunrise_client;
use std::{cell::Cell, rc::Rc, time::Instant};

#[path = "multiaccount_render_lifecycle.rs"]
mod rendering;

mod gfx {
    use super::*;
    #[derive(Default)]
    pub struct Renderer(pub Rc<Cell<usize>>);
    impl Renderer {
        pub fn wait_submissions(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
}

mod game {
    use super::*;
    #[derive(Default)]
    pub struct Streaming {
        pub mesh: bool,
    }

    #[derive(Default)]
    pub struct Client {
        pub renderer: (Option<Box<gfx::Renderer>>,),
        pub window: (Option<()>,),
        pub pending_uploads: (Vec<u32>,),
        pub streaming: Streaming,
        pub world_renderer_ready: bool,
        pub multiaccount_preview_next: Option<Instant>,
        pub multiaccount_preview_frame_ready: bool,
    }

    #[derive(Default)]
    pub struct Options {
        pub headless: bool,
    }

    #[derive(Default)]
    pub struct Common {
        pub options: Options,
    }

    #[derive(Default)]
    pub struct ClientGame<'a> {
        pub client: Client,
        pub common: Common,
        pub loaded: &'a [u32],
        pub rebuilt: Vec<u32>,
        pub lod_clears: usize,
    }

    impl ClientGame<'_> {
        pub fn adopt_renderer(&mut self, renderer: Box<gfx::Renderer>) {
            assert!(self.client.renderer.0.is_none());
            assert!(!self.client.world_renderer_ready);
            self.client.renderer.0 = Some(renderer);
            if self.client.streaming.mesh {
                self.rebuilt.extend(self.loaded);
            }
        }

        pub fn clear_lod(&mut self) {
            assert!(self.client.renderer.0.is_none());
            self.lod_clears += 1;
        }
    }
}

#[test]
fn headless_camera_rebuilds_loaded_chunks_then_drains_once() {
    let mut game = game::ClientGame {
        loaded: &[3, 5],
        ..Default::default()
    };
    game.common.options.headless = true;
    let waits = Rc::new(Cell::new(0));
    rendering::adopt(&mut game, Box::new(gfx::Renderer(waits.clone())));
    assert_eq!(game.rebuilt, [3, 5]);
    assert!(game.client.world_renderer_ready);
    game.client.multiaccount_preview_next = Some(Instant::now());
    game.client.multiaccount_preview_frame_ready = true;
    game.client.pending_uploads.0.push(9);
    rendering::stop_preview(&mut game);
    rendering::stop_preview(&mut game);
    assert_eq!(waits.get(), 1);
    assert_eq!(game.lod_clears, 1);
    assert!(!game.client.streaming.mesh);
    assert!(!game.client.world_renderer_ready);
    assert!(game.client.renderer.0.is_none());
    assert!(game.client.pending_uploads.0.is_empty());
    assert!(!game.client.multiaccount_preview_frame_ready);
}

#[test]
fn a_late_camera_close_cannot_take_a_window_renderer() {
    let mut game = game::ClientGame::default();
    let waits = Rc::new(Cell::new(0));
    game.client.window.0 = Some(());
    rendering::adopt(&mut game, Box::new(gfx::Renderer(waits.clone())));
    game.client.pending_uploads.0.push(42);
    game.client.multiaccount_preview_next = Some(Instant::now());
    rendering::stop_preview(&mut game);
    assert_eq!(waits.get(), 0);
    assert_eq!(game.lod_clears, 0);
    assert!(game.client.renderer.0.is_some());
    assert!(game.client.world_renderer_ready);
    assert!(game.client.streaming.mesh);
    assert_eq!(game.client.pending_uploads.0, [42]);
    assert!(game.client.multiaccount_preview_next.is_none());
}

#[test]
fn handing_the_window_back_restarts_meshing_without_stale_uploads() {
    let mut game = game::ClientGame {
        loaded: &[1],
        ..Default::default()
    };
    for _ in 0..3 {
        game.client.window.0 = Some(());
        rendering::adopt(&mut game, Box::default());
        assert!(game.client.world_renderer_ready);
        game.client.pending_uploads.0.push(2);
        game.client.window.0 = None;
        game.client.renderer.0 = None;
        rendering::detached(&mut game);
        assert!(game.client.pending_uploads.0.is_empty());
        assert!(!game.client.world_renderer_ready);
        assert!(!game.client.streaming.mesh);
    }
    assert_eq!(game.rebuilt, [1, 1, 1]);
    assert_eq!(game.lod_clears, 3);
}
