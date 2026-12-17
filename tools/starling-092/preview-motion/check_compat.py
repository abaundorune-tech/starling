#!/usr/bin/env python3
"""Exercise the actual Starling render gates, allocation and lifecycle paths on the host.

Usage: RUSTC=rustc python3 check_compat.py <prepared-preview-source>
No cargo dependencies, Android SDK, actual GPU or private inputs required.

Extract whole functions (never alter their bodies) so a simulated adapter, texture allocation
failure, surface loss or cutout can be passed through production code. Rustc errors rather
than an invented pass if an interface changes. This is not a GPU, FPS, or phone benchmark.
"""
from pathlib import Path
import argparse
import os
import re
import subprocess
import tempfile


def item(path, name):
    """Match standalone Rust functions/enums/structs closed at their own indentation."""
    source = path.read_text(encoding="utf-8")
    pattern = rf"^( *)(?:pub(?:\([^)]*\))? )?(?:fn|enum|struct) {name}(?=[ (<])"
    found = list(re.finditer(pattern, source, re.M))
    if len(found) != 1:
        raise ValueError(f"{path}: expected one {name}, found {len(found)}")
    start = found[0]
    end = re.search(rf"^{start[1]}}} *$", source[start.end():], re.M)
    if not end:
        raise ValueError(f"{path}: missing end of {name}")
    return source[start.start():start.end()+end.end()] + "\n"


def methods(path, *names):
    return "".join(item(path, name) for name in names)


def generate(tree, baseline):
    src = tree / "crates/sunrise-client-render/src"
    gfx = src / "gfx"
    android = src / "android_display.rs"
    gles = src / "graphics/gles_lite.rs"
    graphics = src / "graphics.rs"
    post = gfx / "world_post.rs"
    lifecycle = gfx / "surface_lifecycle.rs"
    android_lifecycle = gfx / "surface_lifecycle/starling.rs"
    android_controls = src / "android_controls/layout.rs"
    frame_policy = gfx / "frame_policy.rs"
    content = [MOCKS]
    for name in ["GraphicsApi", "Upscaling", "HdrMode", "FrameGeneration"]:
        content += ["#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]\n", item(graphics, name)]
    content += [
        "impl GraphicsApi {",
        methods(gles, "is_gles", "on_device", "for_device", "lite_shader"), "}",
        methods(gfx / "device.rs", "backend_order", "device_search", "drawable_size"),
        methods(gfx / "screenshot.rs", "screenshot_world_scale", "scaled_screenshot_factor", "padded_row"),
        methods(android_controls, "safe_area", "safe_shift"),
        methods(android, "margin", "safe_zone", "interface_safe_zone", "fit_safe_zone"),
        methods(frame_policy, "frame_configuration", "frame_format", "overlay_format"),
        re.search(r"^const MIN_SCALE: .*?;$", post.read_text(), re.M)[0],
        item(post, "reduced_scale"),
        "impl Post {", methods(post, "sizes", "sizes_with_upscale", "prepare", "size"), "}",
        "impl Renderer {",
        methods(lifecycle, "release_surface", "recreate_surface", "resize"),
        methods(android_lifecycle, "suspend", "resume"),
        item(gfx / "shader_pack.rs", "shader_pack_kind"),
        "}",
        BOOT_MOCK, "impl BootRenderer {", methods(gfx / "boot.rs", "suspend", "resume"), "} }",
        BASE_TESTS,
    ]
    if baseline:
        content += ["#[derive(Default)] struct Filter; struct PostEffects; impl Post { fn reset_motion_focus(&mut self) {} }"]
    else:
        content += [focus_src(tree), "} mod graphics { pub use crate::gfx::Graphics;"]
    return "\n".join(content) + "\n}\n"


MOCKS = r"""
#![allow(dead_code, private_interfaces)]
mod gfx {
use std::cell::Cell;
use std::sync::{Arc, Mutex, OnceLock};
type Result<T> = std::result::Result<T, &'static str>;
static ANDROID_VULKAN: OnceLock<bool> = OnceLock::new();
mod log {
    macro_rules! report { ($($field:tt)*) => { let _ = format_args!($($field)*); }; }
    pub(crate) use report as warn;
}
mod pollster { pub fn block_on<T>(v: T) -> T { v } }
mod wgpu {
    use super::*;
    #[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
    pub enum Backends { GL, VULKAN, DX12, #[default] Platform }
    #[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
    pub enum Backend { Gl, Vulkan, #[default] Other }
    #[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
    pub enum PresentMode { Immediate, Mailbox, #[default] Fifo }
    #[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
    pub enum TextureFormat { #[default] Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba16Float, Rgba16Unorm }
    impl TextureFormat {
        pub fn remove_srgb_suffix(self) -> Self {
            match self { Self::Bgra8UnormSrgb => Self::Bgra8Unorm, other => other }
        }
    }
    pub const COPY_BYTES_PER_ROW_ALIGNMENT: u32 = 256;
    pub type TextureView = [u32; 2];
    pub struct RenderPipeline;
    pub struct RenderPipelineDescriptor<'a> {
        pub label: Option<&'a str>, pub layout: Option<&'a ()>, pub vertex:VertexState<'a>,
        pub primitive: (), pub depth_stencil:Option<()>, pub multisample: (),
        pub fragment:Option<FragmentState<'a>>, pub multiview_mask:Option<()>, pub cache:Option<()>,
    }
    pub struct VertexState<'a> {
        pub module:&'a (), pub entry_point:Option<&'a str>, pub compilation_options:(), pub buffers:&'a [()],
    }
    pub struct FragmentState<'a> {
        pub module:&'a (), pub entry_point:Option<&'a str>, pub compilation_options:(),
        pub targets:&'a [Option<ColorTargetState>],
    }
    pub struct ColorTargetState { pub format:TextureFormat,pub blend:Option<()>,pub write_mask:ColorWrites }
    pub enum ColorWrites { ALL }
    #[derive(Default)] pub struct Info { pub backend:Backend }
    impl Device {
        pub fn create_render_pipeline(&self, _: &RenderPipelineDescriptor<'_>) -> RenderPipeline {
            self.pipelines.set(self.pipelines.get()+1);
            RenderPipeline
        }
    }
    pub enum ErrorFilter { Validation, OutOfMemory, Internal }
    pub struct ErrorScope(bool);
    impl ErrorScope {
        pub fn pop(self) -> Option<&'static str> { self.0.then_some("simulated OOM") }
    }
    #[derive(Default)]
    pub struct Device {
        pub max_texture_dimension_2d: u32,
        pub allocations: Cell<usize>,
        pub failures: Cell<usize>,
        pub fail_config: bool, pub fail_pipeline: bool, pub pipelines: Cell<usize>,
    }
    impl Device {
        pub fn limits(&self) -> &Self { self }
        pub fn push_error_scope(&self, cause: ErrorFilter) -> ErrorScope {
            if matches!(cause, ErrorFilter::Internal) { return ErrorScope(self.fail_pipeline); }
            let fail = matches!(cause, ErrorFilter::OutOfMemory) && self.failures.get() > 0;
            if fail { self.failures.set(self.failures.get()-1); }
            ErrorScope(fail)
        }
    }
}
const LINEAR_FRAME: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const WIDE_FRAME: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Unorm;
#[derive(Default)] struct History { size: [u32;2] }
struct WorldTarget { size: [u32;2], color: wgpu::TextureView, depth: wgpu::TextureView, taa: Option<History> }
#[derive(Default)] struct TaaUniform { jitter: [f32;4] }
#[derive(Default)]
struct Post {
    scale: f32, antialias: bool, taa_on: bool, upscale: f32,
    target: Option<WorldTarget>, taa_this_frame: TaaUniform,
    taa: bool, motion: Filter, shader: (), pipeline_layout: (), format: wgpu::TextureFormat,
}
impl Post {
    fn build_target(&self, device: &wgpu::Device, size: [u32;2], history: Option<[u32;2]>) -> WorldTarget {
        assert!(self.target.is_none(), "prior textures retained during resize");
        assert!(size.into_iter().all(|v| (1..=8192).contains(&v)));
        device.allocations.set(device.allocations.get()+1);
        WorldTarget {size, color:size, depth:size, taa:history.map(|size| History {size})}
    }
}
#[derive(Default)] struct Config { width: u32, height: u32, present_mode: wgpu::PresentMode }
impl Config { fn size(&self) -> [u32;2] { [self.width,self.height] } }
#[derive(Default)] struct Events { count:u32, on:bool }
impl Events {
    fn invalidate(&mut self) { self.count += 1; }
    fn wait(&mut self) { self.count += 1; }
    fn stop(&mut self) { self.count += 1; }
    fn stop_to_configure(&mut self) { self.stop(); }
    fn resize(&mut self, _: [u32;2]) { self.count += 1; }
}
#[derive(Default)] struct Instance { fail: bool }
impl Instance {
    fn create_surface(&self, _:()) -> Result<u32> {
        if self.fail { Err("lost surface") } else { Ok(101) }
    }
}
#[derive(Default)]
struct Renderer {
    frame_gen: Events, queue: Events, origin_upload: Events,
    spare_surface: Mutex<Option<u32>>, surface: Option<Arc<u32>>,
    device: wgpu::Device, instance: Instance, window: (), hdr: Option<()>, device_lost: (),
    pack_post: Option<(i32, Option<()>)>, native: Option<()>, external: Option<Events>,
    config: Config, depth:[u32;2], offscreen: Option<[u32;2]>,
    surface_unconfigured: bool, suspended: bool, detached: bool, recreates: usize,
    world_post: Post, resume_pending: bool, mod_depth: [u32;2],
    info: wgpu::Info, gles_lite: bool, gpu_times: Vec<f32>, screenshot:Option<()>, pack_loading:Option<()>,
    post_effects:Option<PostEffects>,
}
impl Renderer {
    fn windowed() -> Self {
        Self {
            surface:Some(Arc::new(54)), config:Config {width:2340,height:1080,..Default::default()},depth:[2340,1080],
            device:wgpu::Device{max_texture_dimension_2d:8192,..Default::default()},
            ..Default::default()
        }
    }
    fn configure(d:&wgpu::Device,_:&u32,_:&Config,_:Option<&()>,_:&())->Result<()> {
        if d.fail_config {Err("injected driver rejection")} else { Ok(()) }
    }
    fn surface_config(&self)->Config { Config {width:self.config.width,height:self.config.height,present_mode:self.config.present_mode} }
    fn surface_recreated(&mut self){ self.recreates+=1; }
    fn configure_surface(&mut self){}
    fn refresh_mod_frame_views(&mut self){}
    fn depth(_: &wgpu::Device, c:&Config) -> [u32;2] {c.size()}
    fn offscreen_target(_: &wgpu::Device, c:&Config) -> [u32;2] {c.size()}
    fn swap_world_depth(&mut self, d:[u32;2]) { self.depth=d; self.mod_depth=d; }
}
"""

BOOT_MOCK = r"""
mod boot {
    use super::*;
    #[derive(Default)] struct BootSurface;
    impl BootSurface {
        fn configure(&self, _: &wgpu::Device, _: &Config) {}
    }
    #[derive(Default)] struct BootInstance { fail: bool }
    impl BootInstance {
        fn create_surface(&self, _: ()) -> Result<BootSurface> {
            if self.fail { Err("injected boot surface loss") } else { Ok(BootSurface) }
        }
    }
    #[derive(Default)] struct BootRenderer {
        config: Config, window: (), device: wgpu::Device, depth: [u32;2],
        surface: Option<BootSurface>, instance: BootInstance, detached: bool,
    }

    #[test]
    fn boot_resume_failed_rotation_retry_preserves_depth() {
        let mut r = BootRenderer {
            surface:Some(BootSurface), config: Config {width:2340,height:1080,..Default::default()},depth:[2340,1080],
            device:wgpu::Device{max_texture_dimension_2d:8192,..Default::default()},
            ..Default::default()
        };
        for [w,h] in [[1080,2340],[2341,1081],[818,407],[1,1],[8192,1],[2340,1080]] {
            let previous=r.depth;
            r.suspend();
            for [bw,bh] in [[0,0],[0,w],[w,8193],[u32::MAX,u32::MAX]] {
                r.resume(bw,bh).unwrap();
                assert!(r.detached && r.surface.is_none());
                assert_eq!(r.config.size(),previous);
            }
            r.instance.fail=true;
            assert!(r.resume(w,h).is_err());
            assert!(r.detached && r.surface.is_none());
            assert_eq!(r.config.size(),previous,"failed boot transition must be atomic");
            r.instance.fail=false;
            r.resume(w,h).unwrap();
            assert!(!r.detached && r.surface.is_some());
            assert_eq!(r.config.size(),[w,h]);
            assert_eq!(r.depth,[w,h]);
        }
    }
"""

BASE_TESTS = r"""
#[test]
fn android_fallback_preserves_gl_only_and_auto_recovery() {
    use GraphicsApi::*;
    use wgpu::Backends::{GL,VULKAN};
    for api in [Auto,Vulkan,OpenGl,GlesLite,Dx12] {
        assert_eq!(api.on_device(None),api);
        assert_eq!(api.on_device(Some(true)),api);
        let expected = if api==OpenGl {OpenGl} else {GlesLite};
        assert_eq!(api.on_device(Some(false)),expected);
        for env in [false,true] {
            for g in [api.on_device(Some(false)), GlesLite, OpenGl] {
                assert_eq!(
                    device_search(g,"android","aarch64",env),
                    [(vec![GL],false),(vec![GL],true)]
                );
            }
        }
        assert!(!api.lite_shader(true,false));
        assert_eq!(api.lite_shader(true,true),api!=OpenGl);
    }
    assert_eq!(device_search(Auto,"android","aarch64",false)[0].0,[VULKAN,GL]);
    assert_eq!(device_search(Vulkan,"android","aarch64",false),
               [(vec![VULKAN],false),(vec![GL],false),(vec![VULKAN],true)]);
}

#[test]
fn hdr_and_pack_fallback_preserve_native_overlay() {
    use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb};
    for mask in 0..128 {
        let (hdr,display,wide,float,coverage,enabled,smooth) = (
            mask&1!=0,mask&2!=0,mask&4!=0,mask&8!=0,mask&16!=0,mask&32!=0,mask&64!=0
        );
        for p in ["none","0.1","0.2","iris"] {
            let wants_hdr = enabled && hdr && (p=="none" || p=="0.2");
            let (f,layered) = frame_configuration(hdr&&smooth,
                (display,wide,float,coverage),Bgra8UnormSrgb,enabled && p=="0.2",wants_hdr);
            assert_eq!(layered, wants_hdr && display && float && coverage);
            let expected = if layered || enabled && p=="0.2" && float { LINEAR_FRAME }
                           else if hdr && display && wide && smooth { WIDE_FRAME }
                           else { Bgra8Unorm };
            assert_eq!(f,expected);
            let overlay = overlay_format(f,layered,Bgra8UnormSrgb);
            assert_eq!(overlay, if f==LINEAR_FRAME && !layered {Bgra8Unorm} else {f});
        }
    }
    let mut r = Renderer::windowed();
    assert_eq!(r.shader_pack_kind(),None);
    r.pack_post=Some((1,None));
    assert_eq!(r.shader_pack_kind(),None);
    r.native=Some(());
    assert_eq!(r.shader_pack_kind(),Some("native"));
    r.pack_post=Some((1,Some(())));
    assert_eq!(r.shader_pack_kind(),Some("iris"));
}

#[test]
fn resize_suspend_recreate_transfer_rollback() {
    let mut r = Renderer::windowed();
    for [w,h] in [[1080,2340],[2401,1081],[818,407],[1,1],[8192,1],[2340,1080]] {
        r.resize(w,h);
        assert!(!r.suspended);
        assert_eq!(r.config.size(),[w,h]);
        assert_eq!(r.depth,[w,h]);
        for [bad_w,bad_h] in [[0,h],[w,0],[0,0],[8193,h],[w,8193],[u32::MAX,u32::MAX]] {
            r.resize(bad_w,bad_h);
            assert!(r.suspended);
            assert_eq!(r.config.size(),[w,h]);
            assert_eq!(r.depth,[w,h]);
        }
        r.resize(w,h);
        r.release_surface();
        assert!(r.surface.is_none());
        let original = r.spare_surface.lock().unwrap().unwrap();
        r.recreate_surface().unwrap();
        assert_eq!(r.surface.as_deref(),Some(&original));
        r.suspend();
        assert!(r.suspended && r.detached && r.surface.is_none());
        assert_eq!(*r.spare_surface.lock().unwrap(),None);
        r.resume(0,0).unwrap();
        assert!(r.suspended && r.detached && r.surface.is_none());
        r.instance.fail=true;
        assert!(r.resume(h,w).is_err());
        assert!(r.suspended && r.detached && r.surface.is_none());
        r.instance.fail=false;
        r.resume(h,w).unwrap();
        assert!(!r.suspended && !r.detached && r.surface.is_some());
        assert_eq!(r.config.size(),[h,w]);
        assert_eq!(r.depth,[h,w],"recovery after first surface creation fails");
        r.device.fail_config=true;
        r.recreate_surface().unwrap();
        assert!(r.surface_unconfigured);
        r.device.fail_config=false;
        r.recreate_surface().unwrap();
        assert!(!r.surface_unconfigured);
    }
    r.surface=None;
    r.offscreen=Some([640,360]);
    r.resize(480,270);
    assert_eq!(r.offscreen,Some([480,270]));
    let n=r.recreates;
    r.recreate_surface().unwrap();
    assert_eq!(n,r.recreates);
    assert!(r.surface.is_none());
}

#[test]
fn no_detached_or_transferred_window_becomes_an_offscreen_camera() {
    for [w,h] in [[1080,2340],[2341,1081],[480,270],[8192,1],[2340,1080]] {
        let mut r=Renderer::windowed();
        r.suspend();
        r.resize(w,h);
        assert!(r.suspended && r.detached && r.surface.is_none() && r.offscreen.is_none());
        assert_eq!(r.recreates,0);
        r.resume(0,0).unwrap();
        r.resize(8193,h);
        assert!(r.suspended && r.detached && r.surface.is_none() && r.offscreen.is_none());
        r.suspend(); // OS withdrew permission again before reporting a valid size.
        r.resize(w,h);
        assert!(r.suspended && r.detached && r.surface.is_none() && r.offscreen.is_none());
        r.resume(0,0).unwrap();
        r.instance.fail=true;
        r.resize(w,h);
        assert!(r.suspended && r.detached && r.surface.is_none() && r.offscreen.is_none());
        assert_eq!(r.config.size(),[2340,1080]);
        r.instance.fail=false;
        r.resize(w,h);
        assert!(r.surface.is_some() && !r.detached && !r.suspended && r.offscreen.is_none());
        assert_eq!(r.recreates,1);
        assert_eq!(r.config.size(),[w,h]);
        assert_eq!(r.depth,[w,h]);
        r.release_surface();
        r.resize(h,w);
        assert!(r.surface.is_none() && r.offscreen.is_none());
        assert_eq!(r.config.size(),[w,h]);
        r.recreate_surface().unwrap();
        assert!(r.surface.is_some() && r.offscreen.is_none());
    }
}

#[test]
fn resumed_world_depth_tracks_mod_and_external_views() {
    let mut r=Renderer::windowed();
    r.external=Some(Events::default());
    r.suspend();
    r.resume(1080,2340).unwrap();
    assert_eq!(r.depth,[1080,2340]);
    assert_eq!(r.mod_depth,r.depth);
    assert_eq!(r.external.unwrap().count,1);
}

#[test]
fn resumed_offscreen_camera_keeps_color_size_matched_to_depth() {
    let mut r=Renderer::windowed();
    r.surface=None;
    r.offscreen=Some(r.config.size());
    r.suspend();
    r.resume(640,360).unwrap();
    assert_eq!(r.depth,[640,360]);
    assert_eq!(r.config.size(),r.depth);
    assert_eq!(r.offscreen,Some(r.depth));
    assert!(r.surface.is_none() && !r.suspended && !r.detached);
}

#[test]
fn world_allocations_reuse_targets_and_match_color_to_depth() {
    let device=wgpu::Device::default();
    for window in [[2340,1080],[1080,2340],[2341,1081],[361,721],[721,361],[1,1],[8192,8192]] {
        let mut p=Post::default();
        for percent in [25,50,51,60,67,75,90,99,100,101,125,200] {
            for mask in 0..8 {
                p.scale=percent as f32/100.0;
                p.antialias=mask&1!=0;
                p.taa_on=mask&2!=0;
                p.upscale=if p.taa_on {1.5} else {1.0};
                let forced=mask&4!=0;
                let wanted=percent!=100 || forced || p.antialias || p.taa_on;
                let pair = p.prepare(&device,window,forced);
                assert_eq!(pair.is_some(),wanted);
                let out=window.map(|v| ((v as f32*p.scale).round() as u32).clamp(1,8192));
                let size=out.map(|v| ((v as f32/p.upscale).round() as u32).max(1));
                assert_eq!(pair,wanted.then_some((size,size)));
                assert_eq!(p.size(),wanted.then_some(size));
                let allocations=device.allocations.get();
                assert_eq!(p.prepare(&device,window,forced),pair);
                assert_eq!(device.allocations.get(),allocations);
            }
        }
    }
}

#[test]
fn memory_pressure_scaled_target_or_direct_draw_never_stale() {
    for failures in 0..10 {
        for percent in [25,50,51,65,75,80,85,90,95,99,100,125,200] {
            let device=wgpu::Device::default();
            let mut p=Post {scale:0.6,..Default::default()};
            p.prepare(&device,[2340,1080],false).unwrap();
            let n=device.allocations.get();
            let requested=percent as f32/100.0;
            p.scale=requested;
            device.failures.set(failures);
            let result=p.prepare(&device,[1080,2340],false);
            assert!(device.allocations.get()-n <= 9);
            if let Some((c,d))=result {
                assert_eq!(c,d);
                assert!(c[0]<c[1]);
                assert!((0.25..=requested).contains(&p.scale));
                assert_eq!(p.size(),Some(c));
            } else {
                assert_eq!(p.size(),None);
                assert_eq!(p.scale,1.0);
            }
            let n=device.allocations.get();
            assert_eq!(p.prepare(&device,[1080,2340],false),result);
            assert_eq!(device.allocations.get(),n);
        }
    }
}

#[test]
fn android_cutouts_keep_gui_native_and_touchable() {
    let cases=[
        ([2340,1080],[90,0,0,72]),
        ([1080,2340],[0,90,0,72]),
        ([2341,1081],[0,0,90,72]),
        ([1081,2341],[0,65,0,55]),
        ([720,361],[40,0,0,13]),
        ([360,720],[0,33,0,8]),
        ([1523,720],[44,23,19,51]),
        ([1200,680],[0,0,0,0]),
    ];
    for (window,cutout) in cases {
        let [w,h]=window;
        for gui_scale in [1.0_f32,1.5,2.0,2.5,3.0,4.0,5.0] {
            let gui=window.map(|d| (d as f32/gui_scale).ceil());
            for margins in [[0,0],[5,8],[20,20],[50,-1]] {
                for hud in [false,true] {
                    let desired = if hud {safe_zone(gui,margins)} else {interface_safe_zone(gui,margins)};
                    let min = if hud {[200.,112.]} else {[320.,240.]};
                    let fitted=fit_safe_zone(window,gui_scale,cutout,desired,min);
                    for i in [0,1] {
                        assert!(fitted[i]+fitted[i+2]<gui[i]);
                        if cutout[i]>0 || cutout[i+2]>0 {
                            assert!(fitted[i]*gui_scale>=cutout[i] as f32);
                            assert!((gui[i]-fitted[i+2])*gui_scale<=(window[i]-cutout[i+2]) as f32);
                        }
                    }
                }
            }
        }
        let safe=safe_area(w,h,cutout);
        for [x,y] in [[0.,0.],[0.83,0.83],[0.,0.83],[0.83,0.]] {
            let [dx,dy]=safe_shift([x,y,0.17,0.17],safe);
            assert!(x+dx+1e-5>=safe[0] && y+dy+1e-5>=safe[1]);
            assert!(x+dx+0.17<=1.00001-safe[2] && y+dy+0.17<=1.00001-safe[3]);
        }
    }
    assert_eq!(fit_safe_zone([1;2],1.,[u32::MAX;4],[0.;4],[320.,240.]),[0.;4]);
}

#[test]
fn scale_capture_preserves_storage_bounds() {
    for window in [[2340,1080],[1080,2340],[2341,1081],[480,270],[8192,8192],[1,1]] {
        for percent in [25,50,65,75,90,99,100,110,200] {
            for quality in [1,2,4,8] {
                let scale=percent as f32/100.;
                let post=screenshot_world_scale(scale);
                assert_eq!(post,scale.min(1.0));
                let k=scaled_screenshot_factor(window,scale,quality,8192,128*1024*1024);
                let [w,h]=window.map(|v| (v as f32*k) as u32);
                assert!(w<=8192 && h<=8192);
                assert!(u64::from(padded_row(w))*u64::from(h)<=128*1024*1024);
            }
        }
    }
}
"""

def replacement_src(gfx):
    # The full async renderer constructor opens a GPU. Exercise only its
    # actual surface-ownership decision and final flags with a mocked window.
    src=(gfx / "renderer_construction.rs").read_text(encoding="utf-8")
    start=src.index('        let previous = match &render_device')
    pre=src[start:src.index('        let Opened {',start)]
    flags=re.search(
        r"^            suspended: waits_for_window .+\n"
        r"            detached: .+\n(?:            //[^\n]*\n)*"
        r"            resume_pending: [^,]+,",
        src,re.M,
    )
    if flags is None:
        raise ValueError("Surface replacement flags not found")
    return REPLACEMENT_TESTS.replace("__PRE__",pre).replace("__FLAGS__",flags[0])


REPLACEMENT_TESTS = r"""
struct Opened { surface: Option<u32> }
enum RendererDevice<'a> {
    Reuse(&'a Renderer),
    ReusePreview(&'a Renderer,[u32;2]),
    Opened(Opened),
    New,
}
struct Size { width:u32, height:u32 }
fn reused(old:&Renderer, size:Size) -> Renderer {
    let render_device=RendererDevice::Reuse(old);
    let offscreen=false;
    let max_side=8192;
__PRE__
    let _=previous;
    // On the waiting path, the constructor keeps config and creates no surface.
    assert!(waits_for_window);
    let mut r=Renderer::windowed();
    r.surface=None;
    r.config=old.surface_config();
    r.depth=old.depth;
    Renderer {
__FLAGS__
        ..r
    }
}
#[test]
fn resume_followed_by_resource_reload_then_valid_resize() {
    let mut old=Renderer::windowed();
    old.suspend();
    old.resume(0,0).unwrap();
    assert!(old.resume_pending && old.detached && old.surface.is_none());
    old.release_surface();
    let mut replacement=reused(&old, Size {width:0,height:0});
    replacement.resize(1080,2340);
    assert!(!replacement.detached && !replacement.suspended && replacement.surface.is_some(),
            "replacement lost resume: detached={} suspended={} surface={:?} pending={}",
            replacement.detached,replacement.suspended,replacement.surface,replacement.resume_pending);
    assert_eq!(replacement.depth,[1080,2340]);
}
#[test]
fn minimized_surface_transfer_then_valid_resize() {
    let mut old=Renderer::windowed();
    old.resize(0,0);
    assert!(!old.detached && old.suspended && old.surface.is_some());
    old.release_surface();
    let mut replacement=reused(&old, Size {width:0,height:0});
    drop(old);
    replacement.resize(1080,2340);
    assert!(!replacement.detached && !replacement.suspended && replacement.surface.is_some());
    assert_eq!(replacement.depth,[1080,2340]);
}
#[test]
fn resource_reload_while_actually_suspended_must_not_reattach() {
    let mut old=Renderer::windowed();
    old.suspend();
    old.release_surface();
    let mut replacement=reused(&old, Size {width:0,height:0});
    replacement.resize(1080,2340);
    assert!(replacement.detached && replacement.suspended && replacement.surface.is_none());
}
#[cfg(target_os="android")]
#[test]
fn mobile_aba_rush_to_pause_and_back() {
    let mut g=Graphics::compatible(100);
    let mut f=Frame::default();
    let mut r=Renderer::android(100);
    for _ in 0..100 {r.draw_moving(&g,&mut f);}
    assert_eq!(r.world_post.size(),Some([1755,810]));
    g.motion_focus=false;
    let status=r.draw_moving(&g,&mut f);
    assert!(!status.active && !status.eligible && !status.reduced);
    assert!(r.world_post.size().is_none());
    g.motion_focus=true;
    for _ in 0..100 {r.draw_moving(&g,&mut f);}
    assert_eq!(r.world_post.size(),Some([1755,810]));
    r.suspend();
    r.resize(1080,2340);
    assert!(r.detached && r.suspended && r.surface.is_none());
    r.resume(0,0).unwrap();
    r.resize(1080,2340);
    assert_eq!(r.depth,[1080,2340]);
    assert!(r.surface.is_some());
    assert!(!r.draw_moving(&g,&mut f).active);
    for _ in 0..100 {r.draw_moving(&g,&mut f);}
    assert_eq!(r.world_post.size(),Some([810,1755]));
    for _ in 0..63 {
        r.request(&g);
        let planned=r.motion_focus_scale(&f,true);
        r.world_post.prepare_motion(&r.device,r.config.size(),false,planned);
    }
    assert!(r.world_post.size().is_none());
    assert_eq!(r.depth,[1080,2340]);
}
"""


def focus_src(tree):
    src = tree / "crates/sunrise-client-render/src"
    gfx = src / 'gfx'
    motion = gfx / 'world_post/motion.rs'
    game = tree / "crates/sunrise-client-gameplay/src/game"
    client = (game / "game_client.rs").read_text(encoding="utf-8")
    gate = re.search(r"let playing = !background_account[^;]+;(?=\s*renderer\.request_motion_focus\()", client)
    if gate is None:
        raise ValueError("Foreground redraw gate not found")
    modules = []
    for module in ["motion_focus","motion_probe"]:
        path = gfx / f"{module}.rs"
        code = path.read_text(encoding="utf-8").split("#[cfg(test)]", 1)[0]
        modules += [f"mod {module} {{", code, "}"]
    post_chain = src / "post_chain.rs"
    if "fn motion_focus_safe" in post_chain.read_text(encoding="utf-8"):
        modules += ["impl Effects<'_> {", item(post_chain, "motion_focus_safe"), "}"]
    return "\n".join(modules + [
        MOTION_MOCK,
        "impl Play { fn playing(&self, background_account: bool) -> bool {", gate[0], "playing }",
        item(game / "interface/screen_backgrounds_client.rs","sync_requested_post_effects"), "}",
        "impl Graphics {", item(src / "graphics.rs", "motion_focus_blocker"), "}",
        "#[derive(Default)]", item(motion,"Status"),
        "#[derive(Default)]", item(motion,"Filter"),
        "impl Renderer {", methods(motion,"request_motion_focus","cancel_motion_focus","motion_focus_scale"), "}",
        "impl Post {", methods(motion,"reset_motion_focus","motion_filter","focus_ready","prepare_motion"), "}",
        MOTION_TESTS, replacement_src(gfx),
    ])


MOTION_MOCK = r"""
use motion_probe::{Camera, Probe, Request, Route};
type Targets = (wgpu::TextureView, wgpu::TextureView);
#[derive(Default)] pub struct Graphics {
    api: GraphicsApi, motion_focus: bool, target_fps: u32, resolution_scale: u32,
    dynamic_resolution: bool, fxaa: bool, taa: bool, upscaling: Upscaling,
    frame_generation: FrameGeneration, hdr: HdrMode, shader_pack: String,
}
#[derive(Default)] struct View([f64;3]);
impl View { fn to_array(&self) -> [f64;3] { self.0 } }
#[derive(Default)] struct ResourceSource(u8);
impl ResourceSource {
    fn same_generation(&self, root:&Self) -> bool { self.0==root.0 }
}
struct Chain { passes:Vec<()> }
struct ChainSlot { chain:Option<Chain> }
#[derive(Default)] struct PostEffects {
    root:ResourceSource,
    pending:std::collections::HashSet<String>,
    failed:std::collections::HashSet<String>,
    chain_ids:std::collections::HashMap<String,usize>,
    chains:Vec<ChainSlot>,
}
impl PostEffects {
    fn vanilla() -> Self {
        let mut p=Self::default();
        p.chain_ids.insert("minecraft:end_of_frame".into(),0);
        p.chains.push(ChainSlot {chain:None});
        p
    }
}
struct Effects<'a> { effects:&'a [String], root:&'a ResourceSource }
impl Default for Effects<'_> {
    fn default() -> Self { Self { effects:&[], root:&ResourceSource(0) } }
}
#[derive(Default)] struct Frame<'a> {
    camera: View, yaw: f32, pitch: f32, first_person: bool, title: bool,
    menu_blur: Option<()>, menu_blur_cache: bool, post_effects: Effects<'a>,
}
#[derive(Default,PartialEq)] enum Screen { #[default] Playing, Menu }
#[derive(Default)] struct Streaming(bool);
impl Streaming { fn terrain_loading(&self) -> bool { self.0 } }
#[derive(Default)] struct Game {
    multiaccount_preview_next: Option<()>, focused: bool, screen: Screen,
    title:(Option<()>,), pending_entry:(Option<()>,), integrated_starting:Option<()>,
    pack_reload:(Option<()>,), pending_pack_reload:bool, reload_overlay:Option<()>,
    streaming: Streaming, post_effects:Vec<String>, spectated_post_effect_active:bool,
    spectated_post_effect:Option<&'static str>,
}
struct Common { pause: bool, player: Option<()> }
struct Play { client: Game, common: Common }
struct GpuChecks;
impl GpuChecks {
    fn push(_: &wgpu::Device) -> Self { Self }
    fn pop(self) -> Option<&'static str> { None }
}
impl Renderer {
    fn android(ceiling: u32) -> Self {
        let mut r = Self::windowed();
        r.info.backend = wgpu::Backend::Vulkan;
        r.world_post.scale=ceiling as f32 / 100.;
        r.world_post.upscale=1.;
        r.gpu_times=vec![32.0];
        r
    }
    fn request(&mut self, g:&Graphics) {
        self.request_motion_focus(g,true,32.0,60);
    }
    fn draw_moving(&mut self, g:&Graphics, frame:&mut Frame) -> Status {
        frame.yaw += 2.0;
        self.request(g);
        let planned=self.motion_focus_scale(frame,true);
        let (_,status)=self.world_post.prepare_motion(&self.device,self.config.size(),false,planned);
        status
    }
}
impl Graphics {
    fn compatible(ceiling: u32) -> Self {
        Self {motion_focus:true,api:GraphicsApi::Auto,target_fps:60,resolution_scale:ceiling,..Self::default()}
    }
}
"""

MOTION_TESTS = r"""
#[cfg(target_os="android")]
#[test]
fn gameplay_vanilla_request_and_pack_override_are_distinguishable() {
    // Use the real request builder: ordinary frames are NOT an empty list.
    let g=Graphics::compatible(100);
    let mut r=Renderer::android(100);
    let mut play=Play {
        common:Common { pause:false, player:Some(()) },
        client:Game { focused:true, ..Default::default() },
    };
    let mut list=Vec::new();
    play.sync_requested_post_effects(&mut list,std::iter::empty());
    let id="minecraft:end_of_frame";
    assert_eq!(list,[id]);
    assert!(play.playing(false));
    let mut f=Frame::default();
    f.post_effects.effects=&list;
    // Unclassified first frame: use the original path until the cache is known.
    assert!(!r.draw_moving(&g,&mut f).eligible);
    r.post_effects=Some(PostEffects::vanilla());
    for _ in 0..100 { assert!(r.draw_moving(&g,&mut f).eligible,"ordinary loaded vanilla frame blocked"); }
    assert_eq!(r.world_post.size(),Some([1755,810]));
    // An override at the same identifier must not be mistaken for vanilla.
    for state in 0..6 {
        let mut p=PostEffects::vanilla();
        match state {
            0 => { p.pending.insert(id.into()); }
            1 => { p.failed.insert(id.into()); }
            2 => { p.root=ResourceSource(1); }
            3 => { p.chain_ids.clear(); }
            4 => { p.chains[0].chain=Some(Chain {passes:vec![()]}); }
            _ => { p.chains[0].chain=Some(Chain {passes:vec![]}); }
        }
        r.post_effects=Some(p);
        let s=r.draw_moving(&g,&mut f);
        assert_eq!(s.eligible,state==5, "unexpected behavior in state {state}");
        assert!(!s.active && !s.reduced);
        assert!(r.world_post.size().is_none());
    }
    for kind in 0..3 {
        let mut list=Vec::new();
        play.client.post_effects=if kind==0 { vec!["custom:server".into()] } else {vec![]};
        play.client.spectated_post_effect_active=kind==1;
        play.client.spectated_post_effect=Some("custom:entity");
        play.sync_requested_post_effects(&mut list,(kind==2).then_some("custom:extra"));
        assert_eq!(list.len(),2);
        let mut f=Frame::default();
        f.post_effects.effects=&list;
        let s=r.draw_moving(&g,&mut f);
        assert!(!s.eligible && !s.active);
    }
}

#[cfg(target_os="android")]
#[test]
fn compositor_pacing_not_a_signal_to_reduce_resolution() {
    let g=Graphics::compatible(100);
    let mut f=Frame::default();
    let mut r=Renderer::android(100);
    r.gpu_times.clear();
    r.config.present_mode=wgpu::PresentMode::Fifo;
    for _ in 0..120 {
        let s=r.draw_moving(&g,&mut f);
        assert!(s.eligible && !s.reduced && !s.active);
    }
    for mode in [wgpu::PresentMode::Immediate,wgpu::PresentMode::Mailbox] {
        r.config.present_mode=mode;
        for _ in 0..120 {r.draw_moving(&g,&mut f);}
        assert_eq!(r.world_post.size(),Some([1755,810]));
        r.config.present_mode=wgpu::PresentMode::Fifo;
        assert!(!r.draw_moving(&g,&mut f).active);
        assert!(r.world_post.size().is_none());
    }
}

#[test]
fn profile_combinations_and_explicit_opt_in() {
    use GraphicsApi::*;
    use Upscaling::*;
    let mut r=Renderer::android(100);
    let mut tested=0;
    let mut accepted=0;
    for api in [Auto,Vulkan,OpenGl,GlesLite,Dx12] {
        for resolution_scale in [25,49,50,51,75,99,100,101,125,200] {
            r.world_post.scale=resolution_scale as f32/100.;
            for hdr in [HdrMode::Off,HdrMode::Auto,HdrMode::On] {
                for upscaling in [Native,Quality,Balanced,Performance,UltraPerformance] {
                    for mask in 0..64 {
                        let enabled=mask&32!=0;
                        let g=Graphics {
                            api, resolution_scale, hdr, upscaling,
                            dynamic_resolution:mask&1!=0, fxaa:mask&2!=0, taa:mask&4!=0,
                            frame_generation:if mask&8==0 {FrameGeneration::Off} else {FrameGeneration::Fsr31},
                            shader_pack:if mask&16==0 {String::new()} else {"active.zip".into()},
                            motion_focus:enabled, target_fps:60,
                        };
                        let supports=matches!(api,Vulkan|Auto)
                            && (50..=100).contains(&resolution_scale)
                            && hdr==HdrMode::Off && upscaling==Native && mask&31==0;
                        assert_eq!(g.motion_focus_blocker().is_none(),supports);
                        r.request(&g);
                        let actual=r.motion_focus_scale(&Frame::default(),true);
                        let expected=supports && enabled && cfg!(target_os="android");
                        assert_eq!(actual, expected.then_some(resolution_scale));
                        accepted+=usize::from(actual.is_some());
                        tested+=1;
                    }
                }
            }
        }
    }
    assert_eq!(tested,48000);
    assert_eq!(accepted,if cfg!(target_os="android") {10} else {0});
    assert_eq!(r.device.pipelines.get(),0,"gate alone must never allocate");
}

#[cfg(target_os="android")]
#[test]
fn foreground_only_not_pause_clone_menu_or_loading() {
    let g=Graphics::compatible(100);
    let mut r=Renderer::android(100);
    for mask in 0..4096 {
        let on=|bit: i32| (mask & (1i32<<bit)) != 0;
        let play=Play {
            client:Game {
                multiaccount_preview_next:on(1).then_some(()),
                focused:!on(2), screen:if on(4) { Screen::Menu } else { Screen::Playing },
                title:(on(5).then_some(()),), pending_entry:(on(6).then_some(()),),
                integrated_starting:on(7).then_some(()), pack_reload:(on(8).then_some(()),),
                pending_pack_reload:on(9), reload_overlay:on(10).then_some(()),
                streaming:Streaming(on(11)), ..Default::default()
            },
            common:Common { pause:on(3), player:Some(()) },
        };
        r.request_motion_focus(&g,play.playing(on(0)),32.0,60);
        let got=r.motion_focus_scale(&Frame::default(),true);
        assert_eq!(got,(mask==0).then_some(100), "foreground mask {mask:#x}");
    }
}

#[cfg(target_os="android")]
#[test]
fn live_adapter_targets_and_post_effects_override_saved_preferences() {
    let g=Graphics::compatible(100);
    let mut r=Renderer::android(100);
    let mut f=Frame::default();
    let mut accepted=0;
    // Test the live renderer and profile separately: a driver can fall back
    // to GL even though the saved API is Auto or Vulkan.
    let chain=["test:visual-effect".to_owned()];
    for mask in 0..(1<<20) {
        let on=|bit: i32| (mask & (1i32<<bit)) != 0;
        r.info.backend=if on(0) {wgpu::Backend::Gl} else {wgpu::Backend::Vulkan};
        r.gles_lite=on(1);
        r.suspended=on(2);
        r.detached=on(3);
        r.offscreen=on(4).then_some([640,360]);
        r.screenshot=on(5).then_some(());
        f.title=on(6);
        f.menu_blur=on(7).then_some(());
        f.menu_blur_cache=on(8);
        r.hdr=on(9).then_some(());
        r.native=on(10).then_some(());
        r.pack_post=Some((1,on(11).then_some(())));
        r.pack_loading=on(12).then_some(());
        r.external=on(13).then(Events::default);
        f.post_effects.effects=if on(14) {&chain} else {&[]};
        r.frame_gen.on=on(15);
        r.world_post.antialias=on(16);
        r.world_post.taa=on(17);
        r.world_post.upscale=if on(18) {1.5} else {1.0};
        r.request(&g);
        let actual=r.motion_focus_scale(&f,!on(19));
        assert_eq!(actual, (mask==0).then_some(100),"unsafe route {mask:#x}");
        accepted+=usize::from(actual.is_some());
    }
    assert_eq!(accepted,1);
    let mut r=Renderer::android(100);
    r.surface=None;
    r.request(&g);
    assert_eq!(r.motion_focus_scale(&Frame::default(),true),None);
    for side in [0,1,127,128,129,8191,8192,8193,u32::MAX] {
        for size in [[side,1080],[2340,side]] {
            let mut r=Renderer::android(100);
            [r.config.width,r.config.height]=size;
            r.request(&g);
            assert_eq!(r.motion_focus_scale(&Frame::default(),true),(128..=8192).contains(&side).then_some(100));
        }
    }
}

#[cfg(target_os="android")]
#[test]
fn scaled_draw_is_reversible_and_never_changes_window_or_hud() {
    for ceiling in [50,51,62,67,75,88,99,100] {
        let g=Graphics::compatible(ceiling);
        let mut r=Renderer::android(ceiling);
        let mut frame=Frame::default();
        for [w,h] in [[2340,1080],[1080,2340],[2341,1081],[818,407]] {
            r.resize(w,h);
            for _ in 0..100 {
                let status=r.draw_moving(&g,&mut frame);
                assert!(status.eligible);
                assert_eq!(status.active,r.world_post.motion_filter().is_some());
                assert_eq!(r.world_post.scale,ceiling as f32 /100.);
                assert_eq!(r.config.size(),[w,h]);
                assert_eq!(r.depth,[w,h]);
            }
            let floor=(ceiling*3).div_ceil(4).max(50);
            let scaled=[w,h].map(|s| (s as f32 * (floor as f32/100.)).round() as u32);
            assert_eq!(r.world_post.size(),Some(scaled));
            assert!(r.world_post.motion_filter().is_some());
            for _ in 0..100 {
                r.request(&g);
                let planned=r.motion_focus_scale(&frame,true);
                r.world_post.prepare_motion(&r.device,[w,h],false,planned);
            }
            let restored=[w,h].map(|s| (s as f32 * (ceiling as f32/100.)).round() as u32);
            assert_eq!(r.world_post.size(),(ceiling<100).then_some(restored));
            assert_eq!(r.device.pipelines.get(),1,"reuse the single pipeline");
        }
    }
}

#[cfg(target_os="android")]
#[test]
fn cancel_or_lifecycle_changes_drop_queued_scale_and_old_pressure() {
    let g=Graphics::compatible(100);
    for event in 0..8 {
        let mut r=Renderer::android(100);
        let mut frame=Frame::default();
        for _ in 0..100 {r.draw_moving(&g,&mut frame);}
        assert!(r.world_post.motion_filter().is_some());
        r.request(&g);
        match event {
            0 => r.cancel_motion_focus(),
            1 => r.resize(1080,2340),
            2 => r.resize(2340,1080),
            3 => {r.suspend();r.resume(2340,1080).unwrap();}
            4 => {r.release_surface(); r.recreate_surface().unwrap();}
            5 => r.recreate_surface().unwrap(),
            6 => {r.resize(0,0);r.resize(2340,1080);}
            _ => r.request_motion_focus(&g,false,32.,60),
        }
        assert_eq!(r.motion_focus_scale(&frame,true),None, "event {event} leaked previous request");
        assert!(r.world_post.motion_filter().is_none());
        r.request(&g);
        assert_eq!(r.motion_focus_scale(&frame,true),Some(100));
    }
}

#[cfg(target_os="android")]
#[test]
fn pipeline_failure_or_target_oom_keeps_usable_standard_path() {
    for ceiling in [50,65,75,88,100] {
        let g=Graphics::compatible(ceiling);
        let mut r=Renderer::android(ceiling);
        let mut f=Frame::default();
        r.device.fail_pipeline=true;
        for _ in 0..30 {
            let s=r.draw_moving(&g,&mut f);
            assert!(!s.eligible && !s.active && !s.reduced);
            assert!(r.world_post.motion_filter().is_none());
        }
        assert_eq!(r.device.pipelines.get(),1,"failed pipeline must not retry per frame");
        assert_eq!(r.world_post.scale,ceiling as f32/100.);
        for failures in 1..=10 {
            let mut r=Renderer::android(ceiling);
            r.device.failures.set(failures);
            let percent=(ceiling*3).div_ceil(4).max(50);
            let (pair,s)=r.world_post.prepare_motion(&r.device,r.config.size(),false,Some(percent));
            assert!(!s.eligible && !s.active && !s.reduced);
            assert!(r.world_post.motion.refused);
            assert!(r.world_post.motion_filter().is_none());
            let actual=r.world_post.scale;
            if let Some((c,d))=pair {
                assert_eq!(c,d);
                assert_eq!(r.world_post.size(),Some(c));
                assert!(actual < percent as f32/100.);
            } else {
                assert_eq!(actual,1.);
                assert!(r.world_post.size().is_none());
            }
            let allocations=r.device.allocations.get();
            let s=r.draw_moving(&g,&mut f);
            assert!(!s.eligible && !s.active && !s.reduced);
            assert_eq!(r.device.allocations.get(),allocations);
            assert_eq!(r.world_post.scale,actual);
        }
    }
}
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tree", type=Path)
    parser.add_argument("--baseline", action="store_true", help="Run the P34 controls without Motion Focus tests.")
    args=parser.parse_args()
    code=generate(args.tree.resolve(),args.baseline)
    with tempfile.TemporaryDirectory(prefix="starling-compat-") as tmp:
        path=Path(tmp)/"compat.rs"
        path.write_text(code, encoding="utf-8")
        out=path.with_suffix("")
        rustc=[os.environ.get("RUSTC","rustc"),"--edition=2024","--test",str(path),"-o",str(out)]
        if args.baseline:
            subprocess.run(rustc,check=True)
        else:
            # First prove the real non-Android guard stays off on the host. Then
            # select only the Android branches of these isolated Rust functions.
            # Both runs are native host binaries, NOT Android device tests.
            subprocess.run(rustc,check=True)
            subprocess.run([str(out),"--exact","gfx::profile_combinations_and_explicit_opt_in"],check=True)
            subprocess.run(rustc+["--cfg",'target_os="android"',"-Aexplicit_builtin_cfgs_in_flags"],check=True)
        subprocess.run([str(out),"--nocapture"],check=True)


if __name__=="__main__":
    main()

