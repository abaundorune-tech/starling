#!/usr/bin/env python3
"""Exercise the actual launcher / boot glue against a synthetic window and GPU."""
import os, re, subprocess, sys, tempfile
from pathlib import Path

def method(path, name):
    text = path.read_text()
    matches = re.findall(r"^    pub fn "+name+r"\(.*?^    \}$", text, re.S|re.M)
    if len(matches) != 1:
        raise RuntimeError(f"Expected one public method {name} in {path}")
    return matches[0]

def generate(src):
    boot = src/'crates/sunrise-client-render/src/gfx/boot.rs'
    menu = src/'crates/sunrise-client/src/ha_launcher/game.rs'
    shell = (menu.parent/"launcher_shell.rs").read_text()
    viewport = shell[shell.index("#[derive(Clone, Copy, Debug, PartialEq)]"):shell.index("/// Measure the quick switches")]
    return """
#![allow(dead_code, private_interfaces)]
type Result<T> = std::result::Result<T, &'static str>;
mod android { pub fn first_frame_shown() {} }
#[derive(Clone, Copy, Default)] struct Surface { width: u32, height: u32 }
#[derive(Default)] struct Window { size: Surface }
impl Window { fn inner_size(&self) -> Surface { self.size } }
#[derive(Default)] struct Device;
impl Device { fn limits(&self) -> Limits { Limits { max_texture_dimension_2d: 8192 } } }
struct Limits { max_texture_dimension_2d: u32 }
#[derive(Default)] struct Instance { fail: bool }
impl Instance {
    fn create_surface(&self, _: ()) -> Result<Screen> {
        if self.fail { Err("injected screen failure") } else { Ok(Screen) }
    }
}
struct Screen;
impl Screen { fn configure(&self, _: &Device, _: &Surface) {} }
struct HudBatch;
struct Renderer { window: Window, config: Surface, suspended: bool, shown: bool, boot: boot::BootRenderer }
impl Renderer {
    fn depth(_: &Device, s: &Surface) -> [u32;2] { [s.width,s.height] }
""" + '\n'.join(method(menu,k) for k in ('resize','has_presented','recreate_surface','suspend_surface','render')) + """
}
mod boot {
    use super::*;
    #[derive(Default)]
    pub(super) struct BootRenderer {
        pub(super) depth: [u32;2], pub(super) config: Surface, pub(super) detached: bool, pub(super) surface: Option<Screen>,
        pub(super) instance: Instance, pub(super) window: (), pub(super) device: Device,
    }
    impl BootRenderer {
        pub(super) fn render(&mut self, _: &HudBatch, _:f32, _:bool) -> Result<bool> { Ok(self.surface.is_some()) }
""" + '\n'.join(method(boot,k) for k in ('size','resize','suspend','resume')) + """
    }
}
""" + viewport + """
fn launcher() -> Renderer {
    let mut r=Renderer{window:Window::default(),config:Surface::default(),suspended:false,shown:false,boot:Default::default()};
    r.window.size=Surface{width:2340,height:1080};
    r.recreate_surface().unwrap();
    assert!(r.render(&HudBatch).unwrap());
    r
}
#[test]
fn launcher_waits_for_resume_before_recreating() {
    let mut r=launcher();
    r.suspend_surface();
    r.resize(1080,2340);
    assert!(!r.render(&HudBatch).unwrap() && r.boot.surface.is_none() && r.suspended);
}
#[test]
fn launcher_does_not_stay_black_after_zero_sized_resume() {
    for [w,h] in [[1080,2340],[2340,1080],[1920,1081]] {
        let mut r=launcher();
        r.suspend_surface();
        r.window.size=Surface::default();
        r.recreate_surface().unwrap();
        r.resize(0,0);
        assert!(r.boot.detached);
        assert!(!r.render(&HudBatch).unwrap());
        r.window.size=Surface{width:w,height:h};
        r.resize(w,h);
        let mut shown=false;
        for _ in 0..2 { shown |= r.render(&HudBatch).unwrap(); }
        assert!(shown && r.has_presented(), "launcher failed to show after 0x0 -> {w}x{h}: suspended={} detached={} has_surface={}",r.suspended,r.boot.detached,r.boot.surface.is_some());
        assert_eq!(r.boot.depth,[w,h]);
    }
}
#[test]
fn launcher_handles_no_resize_or_concurrent_background_and_retry() {
    let mut r=launcher();
    for i in 0..100 {
        r.suspend_surface();
        r.window.size=Surface::default();
        r.recreate_surface().unwrap();
        r.resize(0,0);
        assert!(!r.render(&HudBatch).unwrap());
        r.suspend_surface();
        r.window.size=Surface{width:2340,height:1080};
        assert!(!r.render(&HudBatch).unwrap() && r.boot.surface.is_none());
        r.window.size=Surface::default();
        r.recreate_surface().unwrap();
        r.resize(0,0);
        r.window.size=Surface{width:2340,height:1080};
        if i%2==0 {
            r.boot.instance.fail=true;
            assert!(r.render(&HudBatch).is_err());
            assert!(r.boot.surface.is_none());
            r.boot.instance.fail=false;
        }
        // Some Android firmware returns to the same size without a resize event.
        assert!(!r.render(&HudBatch).unwrap());
        assert!(r.render(&HudBatch).unwrap() && r.has_presented());
        assert_eq!(r.boot.depth,[2340,1080]);
    }
}
#[test]
fn notched_launcher_keeps_retrying_even_without_resized_event() {
    for [w,h] in [[1080,2340],[2340,1080]] {
        for insets in [[0,96,0,120],[84,0,12,120],[120,0,0,80],[0,0,0,0]] {
            let mut r=launcher();
            r.suspend_surface();
            r.resize(0,0);
            r.window.size=Surface::default();
            r.recreate_surface().unwrap();
            // Launcher::open ends with a resize even if inner_size is still zero.
            r.resize(0,0);
            // The first redraw must reach r.render(), which returns false to request
            // another frame. Without follow-up Resized, only that retry can present.
            let view = || Viewport::new([r.config.width,r.config.height],insets,2.0);
            assert!(view().is_some(), "unreachable surface_retry: {}x{} with {insets:?}",r.config.width,r.config.height);
            assert!(!r.render(&HudBatch).unwrap());
            r.window.size=Surface{width:w,height:h};
            assert!(!r.render(&HudBatch).unwrap());
            assert!(r.render(&HudBatch).unwrap());
            assert_eq!(r.boot.depth,[w,h]);
            assert!(r.has_presented());
        }
    }
}
"""

if __name__ == '__main__':
    source = generate(Path(sys.argv[1]).resolve())
    with tempfile.TemporaryDirectory() as td:
        driver,binary=Path(td)/'launcher.rs',Path(td)/'launcher'
        driver.write_text(source)
        subprocess.run([os.environ.get('RUSTC','rustc'),'--edition=2024','--test',str(driver),'-o',str(binary)],check=True)
        sys.exit(subprocess.run([str(binary)]).returncode)

