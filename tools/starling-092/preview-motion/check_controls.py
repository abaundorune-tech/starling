#!/usr/bin/env python3
"""Check Motion Focus configuration, launcher routing and localization without Cargo or an APK."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile


def between(source, start, end):
    i = source.index(start)
    return source[i:source.index(end, i + len(start))]


def function(source, prefix, indent="    "):
    terminator = "\n" + indent + "}"
    return between(source, prefix, terminator) + terminator + "\n"


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def verify_ui(client, render, g, pages, chooser):
    ui = (render / "graphics_ui.rs").read_text(encoding="utf-8")
    keys = [
        "Motion Focus", "Motion Focus (paused)",
        "On turns, scales the world under load. HUD stays sharp. Vulkan only.",
        "50%: filtering only", "Scales the world on turns under load", "Vulkan required",
        "Use 50–100% scale", "Disable dynamic resolution", "Disable AA and upscaling",
        "Disable frame generation", "Disable HDR", "Disable shader packs", "Cannot read graphics",
        "Could not save graphics", "Display and rendering", "Settings for this profile",
        "Rendering mode", "Applies at next launch", "World resolution", "HUD stays sharp",
        "Choose a backend for this profile", "OpenGL ES / experimental", "Vulkan / GPU batching",
        "Vulkan / compatibility", "For older GPUs. Requires ES 3.0+.",
        "Groups terrain draws to reduce CPU work.", "Standard Vulkan terrain path.",
    ]
    catalog = (client / "src/ha_launcher/catalog.rs").read_text(encoding="utf-8")
    text = "\n".join([g, ui, pages, chooser, catalog])
    for key in keys:
        require(f'"{key}"' in text, f"Label no longer matches source: {key}")
    for lang in ("en_us", "de_de", "ru_ru"):
        source = (client / f"assets/sunrise/lang/{lang}.json").read_text(encoding="utf-8")
        data = json.loads(source)
        for key in keys:
            label = data.get(key, "")
            require(label.strip() and (lang == "en_us" or label != key), f"{lang}: {key}")
            require(len(re.findall(r'^\s*' + re.escape(json.dumps(key, ensure_ascii=False)) +
                                   r'\s*:', source, re.M)) == 1, f"{lang}: duplicate {key}")
    for item in ["H::MotionFocus => g.toggle_motion_focus()",
                 "Item::Sunrise(H::MotionFocus) => g.motion_focus",
                 "Item::Sunrise(H::MotionFocus) if !s.sunrise.motion_focus",
                 "| H::MotionFocus", 'H::MotionFocus => labelled(']:
        require(item in ui, f"Missing video switch binding: {item}")
    require(re.search(r'#\[cfg\(target_os = "android"\)\]\s+h\(\s*H::MotionFocus,', ui),
            "Android-only entry missing")
    require("offer_motion_focus(info.backend == wgpu::Backend::Vulkan)" in
            (render / "gfx/ray_query.rs").read_text(encoding="utf-8"), "Missing live adapter probe")
    require("SettingControl::Toggle(opts.sunrise.motion_focus, focus_action)" in pages,
            "Missing settings toggle")
    require("super::pages::motion_focus_control(profile, &g)" in chooser,
            "Missing Play renderer toggle")
    require("if !locked && let Some(c) = ui.clip_rect(rect)" in chooser,
            "Disabled chooser row must not receive touches")
    print(f"Motion Focus: {len(keys)} labels × 3 locales and UI bindings verified.", flush=True)


def host_program(tree):
    render = tree / "crates/sunrise-client-render/src"
    client = tree / "crates/sunrise-client"
    launcher = client / "src/ha_launcher"

    def read(path):
        return path.read_text(encoding="utf-8")

    g = read(render / "graphics.rs")
    gles = read(render / "graphics/gles_lite.rs")
    chooser = read(launcher / "chooser.rs")
    pages = read(launcher / "launcher_pages.rs")
    verify_ui(client, render, g, pages, chooser)
    settings = read(tree / "crates/sunrise-hooks/src/settings.rs")
    blue = read(render / "bluemap.rs")
    lod = read(tree / "crates/sunrise-level/src/lod_data.rs")
    catalog = read(launcher / "catalog.rs")
    return "\n".join([
        "extern crate self as sunrise_level; extern crate self as sunrise_hooks;",
        "pub mod tick_mode {", read(tree / "crates/sunrise-level/src/tick_mode.rs"), "}",
        "pub mod lod {", *[line for line in lod.splitlines()
                            if line.startswith(("pub const MAX_LEVEL:", "pub const MAX_CHUNKS:"))], "}",
        "pub mod bluemap {",
        between(blue, "#[derive(Clone, Debug, Default, PartialEq, Eq)]\npub struct Settings",
                "    /// " + chr(96) + "blueMapRadius:"),
        function(blue, "    pub fn parse_radius("), function(blue, "    pub fn serialize("), "}}",
        "pub mod settings {",
        between(settings, "pub struct FileText {", "/// Each file the stores use"),
        "pub mod engine { use super::FileText; use std::{fs, io, path::Path};",
        between(settings, "    pub fn read(path:", "    /// The keys of"), "}}",
        "pub mod graphics { use std::sync::OnceLock;",
        between(gles, "pub static ANDROID_VULKAN:", "impl GraphicsApi"),
        "impl GraphicsApi {", between(gles, "    pub fn is_gles(", "    /// The shader follows"), "}",
        between(g, "pub const FILE:", "/// Written beside it"),
        function(g, "pub struct Reported {", ""),
        between(g, "fn nits_setting", "/// The farthest LOD Distance"),
        between(g, "#[derive(Clone, Debug, PartialEq)]\npub struct Graphics", "    pub fn load(dir:"),
        between(g, "    pub fn parse(text: &str)", "    /// The settings stores"),
        function(g, "    pub(crate) fn peak_nits("), function(g, "    pub(crate) fn black_level_nits("), "}",
        "mod tests { use super::*; #[test]",
        function(g, "    fn motion_focus_is_strictly_opt_in_and_does_not_change_presets()"),
        "#[test]", function(g, "    fn round_trips()"), "}}",
        "mod ha_launcher { pub mod client { pub use crate::graphics; } pub mod catalog {",
        "#[derive(Clone,Copy,PartialEq,Eq,Default,Debug)]",
        between(catalog, "pub enum RendererMode {", "impl RendererMode"), "}}",
        "mod play_deck {", between(read(launcher / "play_deck.rs"), "use std::{io,", "#[cfg(test)]"), "}",
        "mod pages { #[derive(Clone,Copy,PartialEq,Debug)] pub(super) enum Action {",
        between(pages, "    MotionFocus { profile:", "\n"), "ChooseProfile(u32), ConfirmDeleteProfile(u32), ChooseRenderer(crate::ha_launcher::catalog::RendererMode) }",
        between(pages, "pub(super) fn profile_renderer(", "/// Material 3 switch"),
        """struct Config { profile: u32 }
           struct Catalog { config: Config }
           pub(super) struct Launcher { catalog: Catalog, pub(super) changes: Vec<bool> }
           impl Launcher {
              pub(super) fn new(profile: u32) -> Self {
                 Self { catalog: Catalog { config: Config { profile } }, changes: vec![] }
              }
              fn set_motion_focus(&mut self, enable: bool) { self.changes.push(enable); }
              pub(super) fn dispatch(&mut self, action: Option<Action>) {
                 match action {""",
        between(pages, "            Some(Action::MotionFocus {", "            Some(Action::OpenPerformance)"),
        "_ => {} } } } }",
        "mod chooser { use super::pages::Action;",
        between(chooser, "const ROW_STEP:", "pub(super) enum Kind"),
        between(chooser, "pub(super) struct Chooser", "impl Launcher {"),
        "impl Chooser {", between(chooser, "    fn row_rect(", "    /// The controller reveal"), "}",
        between(chooser, "fn removable_profile(", "#[cfg(test)]"),
        CHOOSER_TEST, "}",
        TESTS,
    ])


CHOOSER_TEST = r"""
#[test]
fn controller_skips_locked_switch_without_shifting_other_rows() {
    for width in [240., 280., 320., 360., 412., 640., 800., 1200.] {
        for locked in [true, false] {
            let switch = Action::MotionFocus { profile: 42, enable: true, locked };
            let next = Action::ChooseRenderer(crate::ha_launcher::catalog::RendererMode::Vulkan);
            let chooser = Chooser {
                title: String::new(), help: String::new(), device: None, create: None,
                choices: vec![(String::new(),String::new(),switch,false),
                              (String::new(),String::new(),next,true)], scroll: 12.0,
            };
            let targets = chooser.navigation(width, 70.);
            assert_eq!(targets.len(), if locked {1} else {2});
            assert_eq!(*targets.last().unwrap(), (chooser.row_rect(width, 70., 1), next));
            for ([x,_,w,h],_) in targets {
                assert!(x>=0. && w>=48. && h>=48. && x+w<=width);
            }
        }
    }
}
"""


TESTS = r"""
use graphics::*;
use ha_launcher::catalog::RendererMode;
use pages::{Action, motion_focus_control, profile_renderer};
use play_deck::{set_motion_focus as set, saved_graphics, scale_state, apply_scale};
use std::fs;

fn dir(name: &str) -> std::path::PathBuf { std::env::temp_dir().join(name) }

#[test]
fn profile_atomic_roundtrip_and_scale_undo() {
    let a = dir("a");
    let b = dir("b");
    fs::create_dir_all(&a).unwrap();
    let input = "plugin:hello:world\r\nresolutionScale:90\r\nfuture:✓\r\n";
    fs::write(a.join(FILE), input).unwrap();
    assert!(!saved_graphics(&b).unwrap().motion_focus);
    assert!(!b.exists());
    assert_eq!(set(&a, true).unwrap(), None);
    assert_eq!(set(&a, true).unwrap(), None);
    assert!(!saved_graphics(&b).unwrap().motion_focus);
    assert_eq!(fs::read_to_string(a.join(FILE)).unwrap(), format!("{input}motionFocus:true\n"));
    assert_eq!(set(&a, false).unwrap(), None);
    assert_eq!(fs::read_to_string(a.join(FILE)).unwrap(), input);
    assert!(apply_scale(&a,false).unwrap());
    assert_eq!(scale_state(&a).unwrap(), (67,Some(90)));
    assert_eq!(set(&a,true).unwrap(), None);
    assert_eq!(scale_state(&a).unwrap(), (67,Some(90)));
    assert!(apply_scale(&a,true).unwrap());
    assert_eq!(scale_state(&a).unwrap(), (90,None));
    assert!(saved_graphics(&a).unwrap().motion_focus);
    assert_eq!(set(&a,false).unwrap(), None);
    assert!(fs::read_to_string(a.join(FILE)).unwrap().contains("future:✓\r\n"));
    assert_eq!(fs::read_dir(&a).unwrap().count(), 1);
    assert_eq!(set(&b,true).unwrap(), None);
    assert!(!saved_graphics(&a).unwrap().motion_focus);
}

#[test]
fn invalid_lossy_or_unreadable_never_overwritten() {
    let d = dir("invalid");
    fs::create_dir_all(&d).unwrap();
    let old = d.join("horizon-graphics.txt");
    let file = d.join(FILE);
    fs::write(&old, "unknown:ok").unwrap();
    let bytes = b"motionFocus:true\nbad:\xFF";
    fs::write(&file, bytes).unwrap();
    assert!(saved_graphics(&d).is_err());
    assert!(set(&d,false).is_err());
    assert_eq!(fs::read(&file).unwrap(), bytes);
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    assert!(set(&d,true).is_err());
    assert!(file.is_dir());
    assert_eq!(fs::read_to_string(old).unwrap(), "unknown:ok");
}

#[test]
fn preserves_legacy_and_deduplicates_whitespace_keys() {
    let d = dir("legacy");
    fs::create_dir_all(&d).unwrap();
    let original = "motionFocus:true\n motionFocus : false\nother:yes\nkeep:unchanged";
    let old = d.join("horizon-graphics.txt");
    fs::write(&old,original).unwrap();
    assert_eq!(set(&d,true).unwrap(), None);
    assert!(saved_graphics(&d).unwrap().motion_focus);
    assert_eq!(fs::read_to_string(&old).unwrap(), original);
    assert_eq!(fs::read_to_string(d.join(FILE)).unwrap(),
               "other:yes\nkeep:unchanged\nmotionFocus:true\n");
}

#[test]
fn stale_actions_locked_profile_switch_and_disabled_recovery() {
    let mut launcher = pages::Launcher::new(17);
    for (profile,locked) in [(16,false),(17,true),(18,true)] {
        launcher.dispatch(Some(Action::MotionFocus { profile, enable:true, locked }));
    }
    assert!(launcher.changes.is_empty());
    let g = Graphics::default();
    let (label, _, action) = motion_focus_control(17,&g);
    assert_eq!(label,"Motion Focus");
    launcher.dispatch(Some(action));
    let blocked = Graphics {api:GraphicsApi::GlesLite,..g.clone()};
    let (_, why, action) = motion_focus_control(17,&blocked);
    assert_eq!(why,"Vulkan required");
    launcher.dispatch(Some(action));
    let paused = Graphics { motion_focus:true, ..blocked };
    let (label,why,action) = motion_focus_control(17,&paused);
    assert_eq!(label,"Motion Focus (paused)");
    assert_eq!(why,"Vulkan required");
    launcher.dispatch(Some(action));
    assert_eq!(launcher.changes, [true,false]);
    assert_eq!(profile_renderer(RendererMode::Vulkan, &paused), RendererMode::OpenGl);
    assert_eq!(profile_renderer(RendererMode::OpenGl, &g), RendererMode::VulkanCompatibility);
}

#[test]
fn rechecks_every_conflict_at_write_and_allows_explicit_off() {
    let d = dir("conflicts");
    fs::create_dir_all(&d).unwrap();
    for g in [
        Graphics {api: GraphicsApi::OpenGl,..Default::default()},
        Graphics {api: GraphicsApi::GlesLite,..Default::default()},
        Graphics {api: GraphicsApi::Dx12,..Default::default()},
        Graphics {resolution_scale: 105,..Default::default()},
        Graphics {dynamic_resolution:true,..Default::default()},
        Graphics {fxaa:true,..Default::default()},
        Graphics {taa:true,..Default::default()},
        Graphics {upscaling:Upscaling::Quality,..Default::default()},
        Graphics {frame_generation:FrameGeneration::Fsr31,..Default::default()},
        Graphics {hdr:HdrMode::Auto,..Default::default()},
        Graphics {hdr:HdrMode::On,..Default::default()},
        Graphics {shader_pack:"example.zip".into(),..Default::default()},
    ] {
        let file = d.join(FILE);
        let before = g.serialize();
        fs::write(&file,&before).unwrap();
        let reason = g.motion_focus_blocker().unwrap();
        assert_eq!(set(&d,true).unwrap(), Some(reason));
        assert_eq!(fs::read_to_string(&file).unwrap(), before);
        fs::write(&file,format!("{before}motionFocus:true\n")).unwrap();
        assert!(saved_graphics(&d).unwrap().motion_focus);
        assert_eq!(set(&d,false).unwrap(), None);
        assert_eq!(fs::read_to_string(&file).unwrap(), before);
    }
}

#[test]
fn game_live_runtime_fallback_keeps_the_preference_reversible() {
    let mut g = Graphics::default();
    assert!(g.motion_focus_blocker().is_none());
    offer_motion_focus(false);
    g.toggle_motion_focus();
    assert!(!g.motion_focus);
    offer_motion_focus(true);
    for scale in [50,51,67,99,100] {
        g.resolution_scale = scale;
        g.toggle_motion_focus();
        assert!(g.motion_focus);
        assert_eq!(g.motion_focus_hint()=="50%: filtering only",scale==50);
        assert_eq!(g.resolution_scale,scale);
        g.toggle_motion_focus();
        assert!(!g.motion_focus);
    }
    g.toggle_motion_focus();
    offer_motion_focus(false);
    assert!(g.motion_focus);
    assert!(g.motion_focus_blocker().is_none());
    assert_eq!(g.motion_focus_display_blocker(), Some("Vulkan required"));
    g.toggle_motion_focus();
    assert_eq!(g,Graphics::default());
}
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tree", type=Path)
    tree = parser.parse_args().tree.resolve()
    program = host_program(tree)
    with tempfile.TemporaryDirectory(prefix="motion-focus-controls-") as tmp:
        path = Path(tmp)
        src = path / "checks.rs"
        src.write_text(program, encoding="utf-8")
        binary = path / "checks"
        env = dict(os.environ, TMPDIR=tmp)
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2024", "--test",
                        "-A", "unused_imports", "-A", "dead_code", str(src), "-o", str(binary)],
                       check=True, env=env, cwd=tmp)
        subprocess.run([str(binary)], check=True, env=env, cwd=tmp)
    print("Host checks only. Android layout, GPU behavior and frame rates require device testing.")


if __name__ == "__main__":
    main()

