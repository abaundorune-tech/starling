#!/usr/bin/env python3
"""Offline QA for the *prepared* Android tree, not the repository's desktop launcher.

Run: python3 check_launcher.py /path/to/preview30-effective
Requires host rustc; does not launch Android, access accounts, or touch player data.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def verify_entry(android):
    """Check declared Android routing separately from the native startup test."""
    ns = "{http://schemas.android.com/apk/res/android}"
    prefix = "io.github.juanluci.starling."
    root = ET.parse(android / "AndroidManifest.xml").getroot()
    app = root.find("application")
    icons = []
    for component in app:
        for intent in component.findall("intent-filter"):
            actions = {a.get(ns+"name") for a in intent.findall("action")}
            categories = {a.get(ns+"name") for a in intent.findall("category")}
            if "android.intent.action.MAIN" in actions and "android.intent.category.LAUNCHER" in categories:
                icons.append(component)
    require(len(icons) == 1, "Expected exactly one launcher icon")
    icon = icons[0]
    require(icon.get(ns+"targetActivity", icon.get(ns+"name")) == prefix+"LauncherActivity",
            "The home-screen icon must go through LauncherActivity")
    activity = {a.get(ns+"name"): a for a in app.findall("activity")}
    for cls in ["RestartActivity", "GameActivity"]:
        require(activity[prefix+cls].get(ns+"exported") == "false", cls+" must stay private")
    require(activity[prefix+"GameActivity"].get(ns+"launchMode") == "singleTask",
            "GameActivity must resume the existing task")
    java = android / "java/io/github/juanluci/starling"
    bridge = (java/"LauncherActivity.java").read_text(encoding="utf-8")
    require("handlesRestart() && intent != null" in bridge and "after > 0 && intent.getBooleanExtra" in bridge,
            "Check the private restart route before enabling a Play handoff")
    require(bridge.count("openNative(false)") >= 2,
            "Home and import must route to the launcher, not to Play")
    native = (java/"StarlingActivity.java").read_text(encoding="utf-8")
    require("gameHandoff = savedInstanceState == null" in native, "Restoration must not replay Play")
    print("Manifest and Java startup routing checks passed.", flush=True)


def verify_language(client, launcher):
    directory = client / "assets/sunrise/lang"
    keys = set()
    for path in launcher.rglob("*.rs"):
        keys.update(re.findall(r'"(starling\.[A-Za-z0-9._-]+)"', path.read_text(encoding="utf-8")))
    require("starling.launcher.cta_play" in keys, "No launcher Play label")
    labels = []
    for code in ["en_us", "ru_ru"]:
        raw = json.loads((directory / (code+".json")).read_text(encoding="utf-8"))
        missing = [k for k in sorted(keys) if not raw.get(k, "").strip() or raw[k] == k]
        require(not missing, f"{code} missing launcher keys: {missing}")
        labels.append(raw)
    for k in keys:
        tokens = [sorted(re.findall(r"\{[^{}]+\}|%\d*\$?[sd]", data[k])) for data in labels]
        require(tokens[0] == tokens[1], f"Translation placeholder mismatch: {k}")
    print(f"{len(keys)} referenced launcher labels: EN/RU presence and placeholders passed.", flush=True)


ROUTE_FIXTURES = r"""
use std::path::{Path, PathBuf};
// Substitute only account/config adapters; start() and take_play() are from the prepared source.
mod accounts {
    pub fn has_owner_in(path: &std::path::Path) -> bool { path.join("owned").exists() }
}
mod catalog {
    use std::path::{Path, PathBuf};
    pub struct Config;
    impl Config {
        pub fn load(_: &Path) -> Self { Config }
        pub fn profile_home(&self, home: &Path) -> PathBuf { home.join("selected-profile") }
    }
}
mod display { pub fn migrate_preferences(_: &crate::catalog::Config, _: &std::path::Path) {} }

#[test]
fn startup_requires_all_three_conditions_and_consumes_intent() {
    let dir = std::env::temp_dir().join("startup-fixture");
    let private = dir.join("private");
    let home = dir.join("home");
    let owner = private.join("accounts/owned");
    std::fs::create_dir_all(owner.parent().unwrap()).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    for owns in [false, true] {
        if owns { std::fs::write(&owner, []).unwrap(); }
        for handoff in [false, true] {
            for pressed in [false, true] {
                if pressed { launch_route::request_play(&private).unwrap(); }
                match start(&private, &home, handoff) {
                    Start::Launcher => assert!(!(owns && pressed && handoff)),
                    Start::Game(profile) => {
                        assert!(owns && pressed && handoff);
                        assert_eq!(profile, home.join("selected-profile"));
                    }
                }
                assert!(matches!(start(&private, &home, true), Start::Launcher));
            }
        }
    }
}
"""

DECK_TEST = r"""
#[test]
fn integer_and_fractional_deck_extents_remain_touchable() {
    for w in (60..=1180).map(|w| w as f32)
        .chain([135.99, 136.01, 143.99, 144.01, 327.99, 328.01, 459.99, 460.01]) {
        for h in (48..=520).step_by(2).map(|h| h as f32)
            .chain([48.01, 111.99, 112.01, 165.99, 166.01, 239.99]) {
            let d = layout(w, h).expect("a 60x48 Play target fits");
            assert!(d.height.is_finite() && d.height <= h+0.01, "height at {w}x{h}");
            let slots = [Some(d.hero), d.cards[0], d.cards[1], d.cards[2], d.cards[3]];
            for (i, slot) in slots.iter().enumerate() {
                let Some([x,y,a,b]) = *slot else { continue; };
                assert!(x >= 0. && y >= 0. && a >= 48. && b >= 48.
                    && x+a <= w+0.01 && y+b <= d.height+0.01,
                    "invalid slot {i}: {slot:?} in {w}x{h}");
                for &[u,v,c,e] in slots[..i].iter().flatten() {
                    assert!(x+a <= u+0.01 || u+c <= x+0.01 || y+b <= v+0.01 || v+e <= y+0.01,
                        "overlap in {w}x{h}: {slots:?}");
                }
            }
        }
    }
}
"""


SHELL_TEST = r"""
#[test]
fn shell_destinations_do_not_steal_content_or_header_taps() {
    fn check(r: [f32;4], w: f32, h: f32) {
        let [x,y,a,b] = r;
        assert!(x >= 0. && y >= 0. && a >= 47.99 && b >= 47.99
                && x+a <= w+0.01 && y+b <= h+0.01, "bad target {r:?} in {w}x{h}");
    }
    fn disjoint([x,y,w,h]: [f32;4], [a,b,c,d]: [f32;4]) -> bool {
        x+w <= a+0.01 || a+c <= x+0.01 || y+h <= b+0.01 || b+d <= y+0.01
    }
    for (w, h) in [(760.,410.), (760.,427.5), (780.,490.), (880.,440.), (963.25,435.),
                   (1024.,600.), (1216.,680.), (340.,640.), (411.,720.), (514.,915.)] {
        for name_width in [0., 64., 110., 174., 480., 1000.] {
            let shell = launcher_shell::Shell::new(w, h, 7, name_width);
            let mut rows = vec![shell.control, shell.account];
            rows.extend((0..7).map(|i| shell.destination(i as f32)));
            for (i,&r) in rows.iter().enumerate() {
                check(r,w,h);
                for &other in &rows[..i] {
                    assert!(disjoint(r, other), "{r:?} vs {other:?} in {w}x{h}");
                }
            }
            assert!(shell.content_x >= 0. && shell.content_x+shell.content_w <= w+0.01);
            let deck = play_deck::layout(shell.content_w, shell.content_h-110.).unwrap();
            for [dx,dy,a,b] in std::iter::once(deck.hero).chain(deck.cards.into_iter().flatten()) {
                let box_ = [shell.content_x+dx, 64.+dy,a,b];
                check(box_,w,h);
                for &other in &rows {
                    assert!(disjoint(box_, other), "play content {box_:?} vs {other:?} in {w}x{h}");
                }
            }
        }
    }
}
"""


def motion_tests(pages, theme):
    # Compile the real Android motion flags and launcher state on the host. The
    # only Android-only method exposed here is the pure system flag setter.
    policy = theme[theme.index("pub mod motion {"):].split("#[cfg(test)]", 1)[0]
    policy = policy.replace('#[cfg(target_os = "android")]', '#[cfg(test)]')
    state = pages[pages.rindex("#[derive", 0, pages.index("enum MotionModal {")):
                  pages.rindex("#[derive", 0, pages.index("pub(super) enum Action {"))]
    return "\n".join(["mod ha_launcher { pub mod client { pub mod ui_theme {", policy, "}}}",
        "mod motion_case { use std::time::Instant; use super::launcher_motion as motion_runtime;",
        "#[derive(Clone, Copy, PartialEq)] enum Page { Play, Settings }",
        "#[derive(Clone, Copy, PartialEq)] enum SettingsCategory { Overview, Launcher }",
        state, r"""
        #[test]
        fn play_is_immediate_and_reduced_motion_settles_without_another_frame() {
            use crate::ha_launcher::client::ui_theme::motion::*;
            for setter in [set_reduced_motion as fn(bool), set_launcher_animations_disabled,
                           set_system_animations_disabled] {
                let mut a = AnimState::default();
                a.step(Page::Play, SettingsCategory::Overview, 0., None);
                assert!(!a.is_active() && a.page_slide == 0.);
                a.step(Page::Settings, SettingsCategory::Launcher, 4., Some(MotionModal::Login));
                a.set_progress(ProgressKind::Catalog, 0., false);
                a.set_progress(ProgressKind::Catalog, 0.5, false);
                assert!(a.is_active() && a.progress_is_active());
                setter(true);
                a.trigger_theme_pulse();
                a.trigger_page_transition();
                a.step(Page::Settings, SettingsCategory::Overview, 1., Some(MotionModal::Chooser));
                assert_eq!((a.page_slide, a.modal_anim, a.theme_pulse), (0., 1., 1.));
                assert_eq!(a.set_progress(ProgressKind::Catalog, 0.75, false), 0.75);
                assert!(!a.is_active() && !a.progress_is_active());
                setter(false);
                a.step(Page::Play, SettingsCategory::Overview, 0., None);
                assert_eq!(a.page_slide, 0.);
            }
        }
        }
        """])


def profile_tests(chooser):
    # The drawing backend is not part of this test. Use the actual row helpers
    # and confirmation constructors, with a minimal action enum and fallback labels.
    return "\n".join([
        "mod chooser {",
        "#[derive(Clone,Copy)] enum Action { Profile, Dismiss, ConfirmDeleteLocal, "
        "ChooseProfile(u32), ConfirmDeleteProfile(u32) }",
        "fn get_or(_: &str, fallback: &str) -> String { fallback.to_owned() }",
        chooser[chooser.index("const ROW_STEP:"):chooser.index("pub(super) enum Kind")],
        chooser[chooser.index("pub(super) struct Chooser"):chooser.index("impl Launcher {")],
        chooser[chooser.index("impl Chooser {"):chooser.index("fn row_rect(")], "}",
        chooser[chooser.index("fn order_profiles("):],
        "}",
    ])


def host_program(launcher, version):
    def source(name):
        return (launcher/(name+".rs")).read_text(encoding="utf-8")

    def module(name):
        path = launcher / (name+".rs")
        require(path.is_file(), f"Missing {path}")
        return f'#[path = {json.dumps(str(path), ensure_ascii=False)}] mod {name};\n'

    parts = [module(name) for name in ["launcher_gesture", "launcher_motion", "launch_route"]]
    theme = (launcher.parent / "android_control_theme.rs").read_text(encoding="utf-8")
    parts.append(motion_tests(source("launcher_pages"), theme))
    if version >= 30:
        parts.extend([module("launcher_shell"), SHELL_TEST, profile_tests(source("chooser"))])
    start = source("mod")
    parts += [ROUTE_FIXTURES, start[start.index("pub enum Start {"):start.index("/// The instance the launcher chose")]]
    # Exercise the actual pure helpers and their own tests without linking the Android renderer.
    deck = source("play_deck")
    parts += ["mod play_deck {", deck[:deck.index("fn read(dir:")], deck[deck.index("#[cfg(test)]"):], DECK_TEST, "}"]
    wardrobe = source("wardrobe")
    parts += ["mod wardrobe {", wardrobe[wardrobe.index("const DETAIL_H:"):wardrobe.index("pub(super) enum CloudAction")],
              wardrobe[wardrobe.rindex("#[cfg(test)]"):], "}"]
    return "\n".join(parts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tree", type=Path)
    parser.add_argument("--version", type=int, default=30)
    args = parser.parse_args()
    tree = args.tree.resolve()
    client = tree / "crates/sunrise-client"
    launcher = client / "src/ha_launcher"
    android = tree / "packaging/android"
    require(f"VERSION_CODE = {args.version}" in (android/"build_apk.py").read_text().splitlines(),
            f"Expected prepared Preview {args.version}")
    verify_entry(android)
    verify_language(client, launcher)
    with tempfile.TemporaryDirectory(prefix="launcher-check-") as tmp:
        root = Path(tmp)
        program = root / "check.rs"
        binary = root / "launcher-check"
        program.write_text(host_program(launcher, args.version), encoding="utf-8")
        env = dict(os.environ, TMPDIR=tmp)
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2024", "--test",
                        "-A", "unused_imports", "-A", "dead_code", str(program), "-o", str(binary)],
                       check=True, cwd=tmp, env=env)
        subprocess.run([str(binary)], check=True, cwd=tmp, env=env)
    print("Host checks only. Physical hit sizes, TalkBack, visual labels, actual launch and FPS require a device.")


if __name__ == "__main__":
    main()
