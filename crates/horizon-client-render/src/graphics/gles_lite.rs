//! Android's renderer choice. The launcher, recovery screen and game all use
//! graphicsApi:gles-lite. Keep the existing Galaxy flag readable by older builds.
use super::{Graphics, GraphicsApi};
use std::sync::OnceLock;

/// Published by Android before either the launcher or the game opens a device.
/// An unavailable PackageManager query must not disable working Vulkan devices.
pub static ANDROID_VULKAN: OnceLock<bool> = OnceLock::new();

impl GraphicsApi {
    /// Read only the preference, without consuming the game's startup
    /// marker or mutating process-wide settings while the launcher is open.
    pub fn saved(dir: &std::path::Path) -> Option<Self> {
        let text = std::fs::read_to_string(dir.join(super::FILE)).ok()?;
        text.lines().rev().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            (key.trim() == "graphicsApi").then(|| Self::from_name(value).unwrap_or_default())
        })
    }

    pub fn is_gles(self) -> bool {
        matches!(self, Self::OpenGl | Self::GlesLite)
    }

    fn on_device(self, vulkan: Option<bool>) -> Self {
        if vulkan == Some(false) && !self.is_gles() {
            Self::GlesLite
        } else {
            self
        }
    }

    pub fn for_device(self) -> Self {
        self.on_device(ANDROID_VULKAN.get().copied())
    }

    /// The shader follows the actual adapter, including Auto's fallback when
    /// a phone advertises Vulkan but cannot supply a usable surface or device.
    pub(crate) fn lite_shader(self, android: bool, gl: bool) -> bool {
        gl && (self == Self::GlesLite || (android && !self.is_gles()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TerrainRenderer {
    Standard,
    GalaxyA16,
    GlesLite,
}

impl TerrainRenderer {
    pub(crate) fn choices(android: bool, vulkan: Option<bool>) -> &'static [Self] {
        use TerrainRenderer::*;
        if !android {
            &[Standard, GalaxyA16]
        } else if vulkan == Some(false) {
            &[Standard, GlesLite]
        } else {
            &[Standard, GalaxyA16, GlesLite]
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::GalaxyA16 => "Galaxy A16 (Mali Vulkan)",
            Self::GlesLite => GraphicsApi::GlesLite.label(),
        }
    }
}

impl Graphics {
    pub(crate) fn terrain_renderer(&self) -> TerrainRenderer {
        match self.api.for_device() {
            GraphicsApi::GlesLite => TerrainRenderer::GlesLite,
            GraphicsApi::OpenGl => TerrainRenderer::Standard,
            _ if self.galaxy_a16_renderer => TerrainRenderer::GalaxyA16,
            _ => TerrainRenderer::Standard,
        }
    }

    pub(crate) fn select_renderer(&mut self, choice: TerrainRenderer) {
        self.galaxy_a16_renderer = choice == TerrainRenderer::GalaxyA16;
        self.api = match choice {
            TerrainRenderer::GlesLite => GraphicsApi::GlesLite,
            TerrainRenderer::GalaxyA16 if self.api.is_gles() => GraphicsApi::Auto,
            // Standard on a phone without Vulkan is the full OpenGL ES renderer.
            TerrainRenderer::Standard if ANDROID_VULKAN.get() == Some(&false) => {
                GraphicsApi::OpenGl
            }
            TerrainRenderer::Standard if self.api == GraphicsApi::GlesLite => GraphicsApi::Auto,
            _ => self.api,
        };
    }

    pub fn select_api(&mut self, api: GraphicsApi) {
        self.api = api;
        if api.is_gles() {
            self.galaxy_a16_renderer = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use GraphicsApi::{Auto, GlesLite, OpenGl, Vulkan};

    #[test]
    fn missing_vulkan_routes_even_stale_preferences_to_gl_without_guessing_by_model() {
        for api in [Auto, Vulkan, GlesLite] {
            assert_eq!(api.on_device(Some(false)), GlesLite);
            assert_eq!(api.on_device(None), api);
            assert_eq!(api.on_device(Some(true)), api);
        }
        assert_eq!(OpenGl.on_device(Some(false)), OpenGl);
        assert!(Auto.lite_shader(true, true));
        assert!(Vulkan.lite_shader(true, true));
        assert!(!Auto.lite_shader(false, true));
        assert!(!OpenGl.lite_shader(true, true));
        assert!(!GlesLite.lite_shader(true, false));
        assert_eq!(
            TerrainRenderer::choices(true, Some(false)),
            [TerrainRenderer::Standard, TerrainRenderer::GlesLite]
        );
    }

    #[test]
    fn legacy_galaxy_and_lite_round_trip_without_changing_the_players_preset() {
        let mut g = Graphics::parse("galaxyA16Renderer:true\nrenderDiagnostics:true\n");
        assert_eq!(g.terrain_renderer(), TerrainRenderer::GalaxyA16);
        let before = g.clone();
        g.select_renderer(TerrainRenderer::GlesLite);
        let mut restored = Graphics::parse(&g.serialize());
        assert_eq!(restored.api, GlesLite);
        assert_eq!(restored.terrain_renderer(), TerrainRenderer::GlesLite);
        assert!(!restored.galaxy_a16_renderer);
        assert!(restored.render_diagnostics);
        assert_eq!(restored.preset, before.preset);
        restored.select_renderer(TerrainRenderer::GalaxyA16);
        assert_eq!(restored.api, Auto);
        assert!(restored.galaxy_a16_renderer);
        restored.select_api(OpenGl);
        assert!(!restored.galaxy_a16_renderer);
        restored.select_renderer(TerrainRenderer::GlesLite);
        restored.select_renderer(TerrainRenderer::Standard);
        assert_eq!(restored.api, Auto);
        assert_eq!(restored.terrain_renderer(), TerrainRenderer::Standard);
    }
}
