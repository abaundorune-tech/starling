#!/usr/bin/env python3
"""Host test for the actual Android launcher switch painter and frame-local shape policy.
No Android device/screenshot is used: record draw operations, assert label/glyph and
shape for each state, then run the genuine viewport/rail geometry unit tests.
"""
import os, subprocess, sys, tempfile
from pathlib import Path
src = Path(sys.argv[1]).resolve() / 'crates/sunrise-client/src'
rustc = os.environ.get('RUSTC', 'rustc')
def method(text, signature):
    start = text.index(signature)
    left = text.index('{', start)
    depth = 1
    for i in range(left+1, len(text)):
        if text[i] == '{': depth += 1
        elif text[i] == '}':
            depth -= 1
            if depth == 0: return text[start:i+1]
    raise AssertionError(signature)
theme = (src/'android_control_theme.rs').read_text()
pages = (src/'ha_launcher/launcher_pages.rs').read_text()
assert theme.count('let r = (self.surface_radius(w, h, radius) * self.density)') == 3
assert 'sunrise_client_render::ui::material::enabled();\n        ui.set_launcher_material(material);' in pages
setup = """
#![allow(dead_code)]
extern crate self as sunrise_client;
mod lang {
    pub struct L;
    impl L { pub fn get(&self, _: &str)->Option<&'static str> { None } }
    pub fn current()->Option<Box<L>> { None }
}
enum Icon { Check }
enum Face { Medium }
fn my3_accent()->u32 { 1 }
fn my3_track()->u32 { 2 }
fn my3_muted()->u32 { 3 }
fn my3_on_accent()->u32 { 4 }
#[derive(Default)]
struct Ui { classic_launcher: bool, ops: Vec<(&'static str, u32)>, labels: Vec<String> }
impl Ui {
    fn rounded(&mut self, _:f32,_:f32,_:f32,_:f32,_:f32,color:u32) { self.ops.push(("round", color)); }
    fn stroke_rounded(&mut self, _:f32,_:f32,_:f32,_:f32,_:f32,_:f32,color:u32) { self.ops.push(("edge", color)); }
    fn icon(&mut self, _:Icon,_:f32,_:f32,_:f32,color:u32) { self.ops.push(("check", color)); }
    fn fill(&mut self, _:f32,_:f32,_:f32,_:f32,color:u32) { self.ops.push(("flat", color)); }
    fn border(&mut self, _:f32,_:f32,_:f32,_:f32,_:f32,color:u32) { self.ops.push(("border", color)); }
    fn text_clipped(&mut self, _:Face,_:f32,_:f32,_:f32,_:f32,_:u32,s:&str) { self.labels.push(s.to_owned()); }
"""
test = """
#[test]
fn two_painters_distinguish_both_checked_states_without_color() {
    for m in [false, true] { for on in [false, true] {
        let mut ui = Ui::default();
        ui.set_launcher_material(m);
        draw_settings_switch(&mut ui, [2., 3., 108., 48.], on);
        assert_eq!(ui.labels, [if on {"On"} else {"Off"}]);
        assert_eq!(ui.ops.iter().any(|&(k,_)| k == "check"), on);
        if m { assert_eq!(ui.ops[0], ("round", if on {1} else {2})); }
        else { assert_eq!(ui.ops[0], ("flat", if on {1} else {2})); }
        ui.labels.clear();
        draw_settings_switch(&mut ui, [2., 3., 52., 48.], on);
        assert!(ui.labels.is_empty(), "compact track must not paint a clipped label");
    }}
}
#[test]
fn classic_affects_only_launcher_surfaces_without_sticky_other_frames() {
    let mut ui = Ui::default();
    for (material,want) in [(true,16.), (false,0.), (true,16.)] {
        ui.set_launcher_material(material);
        assert_eq!(ui.surface_radius(100.,48.,16.), want);
        assert_eq!(ui.surface_radius(8.,8.,4.),4.);
        assert_eq!(Ui::default().surface_radius(100.,48.,16.),16.);
    }
}
"""
with tempfile.TemporaryDirectory() as d:
    path = Path(d)
    body = setup + '\n'.join(method(theme,x) for x in (
        'pub fn set_launcher_material(', 'pub fn classic_launcher(', 'fn surface_radius(')) + '\n}\n'
    body += method(pages, 'pub(super) fn draw_settings_switch(').replace('pub(super)', 'pub(crate)') + test
    (path/'switch.rs').write_text(body)
    for label,source in [('paint',path/'switch.rs'),('layout',src/'ha_launcher/launcher_shell.rs')]:
        exe = path/label
        subprocess.run([rustc,'--edition=2024','-A','dead_code','--test',str(source),'-o',str(exe)],check=True)
        subprocess.run([str(exe)],check=True)
