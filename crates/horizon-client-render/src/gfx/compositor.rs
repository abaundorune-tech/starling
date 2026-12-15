//! Splitscreen: several players' renderers draw offscreen on one device, and the
//! compositor copies each frame into its place on a window's surface. A window holds views but
//! never owns them, so a view can later move to another window (another monitor, detached).
use super::Renderer;
use crate::Result;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::window::Window;

pub struct Compositor {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    present_modes: Vec<wgpu::PresentMode>,
    suspended: bool,
}

/// A small, independently owned copy of an offscreen frame, usable as a HUD picture.
/// A copy is necessary because ordinary offscreen targets are not sampleable. The GPU performs
/// it: no frame pixels are mapped to the CPU. Keep one only for the selected open dashboard.
#[derive(Default)]
pub struct OffscreenPreview {
    frame: Option<PreviewFrame>,
    last_capture: Option<Instant>,
}

struct PreviewFrame {
    device: wgpu::Device,
    texture: wgpu::Texture,
    picture: Arc<crate::hud::pictures::Picture>,
}

impl OffscreenPreview {
    /// Drop the old device's resources on closure, account/session change or device loss.
    pub fn clear(&mut self) {
        self.frame = None;
        self.last_capture = None;
    }

    /// Eight copies per second at most; late frames never trigger a catch-up burst.
    fn due(&self, now: Instant) -> bool {
        self.last_capture
            .is_none_or(|last| now.saturating_duration_since(last) >= Duration::from_millis(125))
    }

    /// Only return a picture to a HUD renderer on the same GPU device.
    pub fn picture_for(&self, renderer: &Renderer) -> Option<Arc<crate::hud::pictures::Picture>> {
        if renderer.device_lost() {
            return None;
        }
        self.picture_on(&renderer.device)
    }

    pub(crate) fn picture_on(
        &self,
        device: &wgpu::Device,
    ) -> Option<Arc<crate::hud::pictures::Picture>> {
        let frame = self.frame.as_ref()?;
        (frame.device == *device).then(|| frame.picture.clone())
    }

    /// Copy only small SDR frames. The caller must resize its offscreen renderer before drawing;
    /// rejecting larger frames avoids accidentally allocating a full-resolution phone screen.
    pub(crate) fn copy_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source: &wgpu::Texture,
    ) -> bool {
        let size = source.size();
        if size.width == 0
            || size.height == 0
            || size.width > 384
            || size.height > 216
            || size.depth_or_array_layers != 1
            || source.dimension() != wgpu::TextureDimension::D2
            || source.sample_count() != 1
            || !source.usage().contains(wgpu::TextureUsages::COPY_SRC)
            || !matches!(
                source.format(),
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
            )
        {
            self.clear();
            return false;
        }
        let replace = self.frame.as_ref().is_none_or(|frame| {
            frame.device != *device
                || frame.texture.size() != size
                || frame.texture.format() != source.format()
        });
        if replace {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Account camera preview"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: source.format(),
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let Some(picture) = crate::hud::pictures::Picture::from_texture(&texture) else {
                self.clear();
                return false;
            };
            self.frame = Some(PreviewFrame {
                device: device.clone(),
                texture,
                picture,
            });
        }
        let Some(frame) = self.frame.as_ref() else {
            return false;
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Account camera frame copy"),
        });
        encoder.copy_texture_to_texture(
            source.as_image_copy(),
            frame.texture.as_image_copy(),
            size,
        );
        queue.submit([encoder.finish()]);
        true
    }
}

impl Renderer {
    /// A compositor for `window` on this renderer's device, presenting on the surface it gave up.
    pub fn compositor(&self, window: Arc<Window>) -> Result<Compositor> {
        // The surface this renderer set aside for its successor (`release_surface`), else a new
        // one: a window can't keep two.
        let spare = self
            .spare_surface
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        let surface = match spare {
            Some(surface) => surface,
            None => self.instance.create_surface(window.clone())?,
        };
        Compositor::new(
            surface,
            &self.adapter,
            &self.device,
            &self.queue,
            window.inner_size().into(),
        )
    }

    /// Whether two renderers can exchange GPU resources without crossing devices.
    pub fn shares_device_with(&self, other: &Renderer) -> bool {
        !self.device_lost() && !other.device_lost() && self.device == other.device
    }

    /// The last offscreen frame (`--offscreen`), for the compositor.
    pub fn offscreen_frame(&self) -> Option<&wgpu::Texture> {
        self.offscreen.as_ref()
    }

    /// Copy the last *rendered* offscreen frame for a dashboard. The caller schedules this only
    /// after a successful draw. Copies are limited to eight per second. `false` also means a
    /// frame was skipped because it was not due; the previous picture remains available then.
    /// Wait for the producer's submit thread, not for the GPU: queue order puts the copy after
    /// the frame without a CPU readback.
    pub fn capture_preview(&mut self, preview: &mut OffscreenPreview) -> bool {
        if self.device_lost() || self.offscreen.is_none() {
            preview.clear();
            return false;
        }
        let now = Instant::now();
        if !preview.due(now) {
            return false;
        }
        self.wait_submissions();
        let Some(frame) = self.offscreen.as_ref() else {
            return false;
        };
        let copied = preview.copy_frame(&self.device, &self.queue, frame);
        if copied {
            preview.last_capture = Some(now);
        }
        copied
    }

    /// Splitscreen turned off: a compositor's surface, set aside for the renderer that draws on
    /// the window again (it takes it, as after `release_surface`).
    pub fn take_back(&self, compositor: Compositor) {
        *self
            .spare_surface
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(compositor.surface);
    }
}

impl Compositor {
    /// Present offscreen BGRA frames on a compatible surface using their existing device.
    /// The surface must support COPY_DST and Bgra8Unorm; unsupported surfaces return an error.
    pub fn new(
        surface: wgpu::Surface<'static>,
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: [u32; 2],
    ) -> Result<Self> {
        let caps = surface.get_capabilities(adapter);
        // ponytail: a plain texture copy needs the offscreen frames' format; a blit pass would
        // take any surface format (Rgba8Unorm on some Linux drivers).
        if !caps.usages.contains(wgpu::TextureUsages::COPY_DST) {
            return Err("surface does not support copying offscreen frames".into());
        }
        let format = wgpu::TextureFormat::Bgra8Unorm;
        if !caps.formats.contains(&format) {
            return Err(format!(
                "splitscreen needs a {format:?} surface; this one offers {:?}",
                caps.formats
            )
            .into());
        }
        let max = device.limits().max_texture_dimension_2d;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
            format,
            width: size[0].clamp(1, max),
            height: size[1].clamp(1, max),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::default(),
        };
        surface.configure(device, &config);
        Ok(Compositor {
            surface,
            device: device.clone(),
            queue: queue.clone(),
            config,
            present_modes: caps.present_modes,
            suspended: !super::drawable_size(size[0], size[1], max),
        })
    }

    /// Vsync on: presents wait for the display. Off: they don't (Mailbox, else Immediate).
    pub fn set_vsync(&mut self, vsync: bool) {
        let mode = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate]
            .into_iter()
            .find(|m| !vsync && self.present_modes.contains(m))
            .unwrap_or(wgpu::PresentMode::Fifo);
        if mode != self.config.present_mode {
            self.config.present_mode = mode;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.suspended =
            !super::drawable_size(width, height, self.device.limits().max_texture_dimension_2d);
        if !self.suspended {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Copy each view's frame to its top-left corner on the window and present. Frames that
    /// don't fit are clipped; parts of the window no view covers (a view before its first frame,
    /// one still at its old size after a resize) are black. Nothing when the window has no frame
    /// to give (occluded, resized, timed out). Returns true when a frame was submitted.
    pub fn present(&mut self, views: &[(&wgpu::Texture, [u32; 2])]) -> bool {
        if self.suspended {
            return false;
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            _ => return false,
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Splitscreen compositor"),
            });
        let target = frame.texture.create_view(&Default::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Splitscreen compositor clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        }));
        for &(texture, [x, y]) in views {
            let [width, height] = clipped_size(
                [texture.width(), texture.height()],
                [x, y],
                [self.config.width, self.config.height],
            );
            if width == 0 || height == 0 {
                continue;
            }
            encoder.copy_texture_to_texture(
                texture.as_image_copy(),
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    ..frame.texture.as_image_copy()
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        true
    }
}

/// Copies never reach past the surface, including while a resized view still has its old frame.
fn clipped_size(view: [u32; 2], at: [u32; 2], surface: [u32; 2]) -> [u32; 2] {
    [
        view[0].min(surface[0].saturating_sub(at[0])),
        view[1].min(surface[1].saturating_sub(at[1])),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_copies_are_limited_and_clear_resets_the_deadline() {
        let now = Instant::now();
        let mut preview = OffscreenPreview::default();
        assert!(preview.due(now));
        preview.last_capture = Some(now);
        assert!(!preview.due(now + Duration::from_millis(124)));
        assert!(preview.due(now + Duration::from_millis(125)));
        assert!(!preview.due(now - Duration::from_millis(1)));
        preview.clear();
        assert!(preview.due(now));
    }

    #[test]
    fn frames_are_clipped_to_the_window_during_resize() {
        assert_eq!(clipped_size([640, 480], [0, 0], [1280, 720]), [640, 480]);
        assert_eq!(
            clipped_size([640, 480], [1000, 600], [1280, 720]),
            [280, 120]
        );
        assert_eq!(clipped_size([640, 480], [1280, 720], [1280, 720]), [0, 0]);
        assert_eq!(
            clipped_size([640, 480], [u32::MAX, 0], [1280, 720]),
            [0, 480]
        );
    }
}
