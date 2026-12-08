//! Opt-in experimental terrain pipeline for the Galaxy A16 4G's Mali GPU.
//! The caller also checks that pipeline creation succeeded before using it.

pub(super) fn supported(android: bool, backend: wgpu::Backend, vendor: u32) -> bool {
    android && backend == wgpu::Backend::Vulkan && vendor == 0x13b5
}

#[derive(Clone, Copy, Default)]
pub(super) struct Frame {
    pub selected: bool,
    pub hdr: bool,
    pub title: bool,
    pub flat: bool,
    pub gpu_culling: bool,
    pub occlusion: bool,
    pub native_pack: bool,
    pub shader_pack: bool,
    pub post_pack: bool,
}

impl Frame {
    pub fn supported(&self) -> bool {
        self.selected
            && !self.hdr
            && !self.title
            && !self.flat
            && !self.gpu_culling
            && !self.occlusion
            && !self.native_pack
            && !self.shader_pack
            && !self.post_pack
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_android_mali_vulkan_is_supported() {
        assert!(supported(true, wgpu::Backend::Vulkan, 0x13b5));
        assert!(!supported(false, wgpu::Backend::Vulkan, 0x13b5));
        assert!(!supported(true, wgpu::Backend::Gl, 0x13b5));
        assert!(!supported(true, wgpu::Backend::Vulkan, 0x5143));
    }

    #[test]
    fn incompatible_frames_fall_back() {
        assert!(!Frame::default().supported());
        let frame = Frame { selected: true, ..Frame::default() };
        assert!(frame.supported());
        macro_rules! blocked {
            ($($field:ident),+) => { $(assert!(!Frame { $field: true, ..frame }.supported(), stringify!($field));)+ };
        }
        blocked!(hdr, title, flat, gpu_culling, occlusion, native_pack, shader_pack, post_pack);
    }
}
