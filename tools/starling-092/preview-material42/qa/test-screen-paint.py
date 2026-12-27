#!/usr/bin/env python3
"""Extract and run exact gated skin functions with recording paint backend."""
import re, subprocess, tempfile,sys
from pathlib import Path
work=Path(sys.argv[1]) if len(sys.argv)>1 else Path('work')
rustc=Path(sys.argv[2] if len(sys.argv)>2 else '../../rust-env/bin/rustc').resolve()
paths=(work/'crates/sunrise-client-render/src/options_ui/ink.rs',work/'crates/sunrise-client-gameplay/src/game/interface/screens/starling.rs',work/'crates/sunrise-client-gameplay/src/game/interface/dialogs/clone_ink.rs')
def extract(txt,start,stop):
 a=txt.index(start);return txt[a:txt.index(stop,a)]
options=extract(paths[0].read_text(),'pub(super) fn enabled','pub(super) fn has_search')
pause=extract(paths[1].read_text(),'    pub(super) fn paint','    pub(super) fn role').replace('sunrise_client::hud::HudAtlas','HudAtlas')
clone=extract(paths[2].read_text(),'pub(super) fn chrome','pub(super) fn button_style')
head=r"""
#![allow(dead_code)]
use std::sync::atomic::{AtomicBool,Ordering};
#[derive(Default)] struct Font;
#[derive(Default)] struct HudAtlas {font: Font}
impl Font { fn width_text(&self,t:&Text)->f32 { t.0.len() as f32 * 6.0 } }
struct Text(&'static str);
struct Dialog { title: Text, status: Text, actions: Vec<u8> }
enum Part { Button {rect:[f32;4], index:usize}, Other }
struct Layout { area:[f32;4], title:(f32,f32), footer:Vec<Part> }
fn actions_of(d:&Dialog)->Option<&[u8]> {Some(&d.actions)}
fn subtitle(d:&Dialog)->Option<(usize,&Text)> {Some((0,&d.status))}
fn rail_width(_:bool,_:f32,_:&[u8])->f32 { 130.0 }
fn status_color(_: &Text)->u32{ 0x85e7cd }
const SAFE_TOP:f32=26.0;
#[derive(Default)] struct HudBatch { width:f32,height:f32, shapes:usize, flat:usize, menus:usize, labels:Vec<&'static str> }
impl HudBatch {fn fill(&mut self, _: &HudAtlas,_:f32,_:f32,_:f32,_:f32,_:u32) {self.flat+=1;} }
pub fn rgba(r:u8,g:u8,b:u8,a:u8)->u32 {u32::from_le_bytes([r,g,b,a])}
mod ui {use super::*;
 pub mod material {
 use super::*;
 pub fn color(c:u32)->u32 { c }
 pub mod ink { use super::*;
 pub const OUTLINE:u32=0x44465d; pub const SURFACE:u32=0x161827;pub const TEXT:u32=0xf5f2ff;
 pub fn shape(b:&mut HudBatch,_:&HudAtlas,_:[f32;4],_:f32,_:u32) { b.shapes+=1; }
 }
 pub static PREF:AtomicBool=AtomicBool::new(false);
 pub fn enabled()->bool {PREF.load(Ordering::Relaxed)}
 }
 pub fn menu_background(b:&mut HudBatch,_:&HudAtlas,_:f32,_:f32,_:f32,_:f32,_:bool) { b.menus+=1; }
 pub fn centered_text(b:&mut HudBatch,_:&HudAtlas,t:&Text,_:f32,_:f32,_:f32,_:u32) {b.labels.push(t.0)}
 pub fn text_scaled(b:&mut HudBatch,_:&HudAtlas,t:&Text,_:f32,_:f32,_:f32,_:u32) {b.labels.push(t.0)}
}
mod options {use super::ui::material; const ON_A_PHONE:bool=true;
 #[derive(Clone,Copy)] pub enum Page {Main,Video,Sound,Controls,Touch,Online,Chat,Mouse,Music,Accessibility,Font,Packs}
"""
tail=r"""
#[test]fn material_pref_controls_options_and_pause() {
 let p=pause::PauseInk {side:42., panel:[8.,24.,400.,220.],heading:[14.,30.,140.,42.]};
 let mut b=HudBatch::default();let a=HudAtlas::default();
 for enabled in [false,true] {
   ui::material::PREF.store(enabled,Ordering::Relaxed);
   for page in [options::Page::Main,options::Page::Video,options::Page::Accessibility] {
    assert_eq!(options::enabled(true,page),enabled);
    assert!(!options::enabled(false,page));
   }
   assert!(!options::enabled(true,options::Page::Packs));
   b.shapes=0;
   assert_eq!(p.paint(&mut b,&a,ui::material::enabled()),p.heading);
   assert_eq!(b.shapes,if enabled {2} else {0});
 }
}
#[test] fn clone_shell_keeps_real_pinned_title_and_status_in_both_themes() {
 let a=HudAtlas::default();let d=Dialog {title:Text("Клон"),status:Text("Online"),actions:vec![7]};
 let layout=Layout {area:[10.,90.,480.,180.],title:(20.,38.),footer:vec![Part::Button{rect:[400.,28.,72.,48.],index:0}]};
 for material in [false,true] {
  let mut b=HudBatch{width:500.,height:300.,..HudBatch::default()};
  clone::chrome(&mut b,&a,&d,&layout,material);
  assert_eq!(b.labels,["Клон","Online"]);
  assert_eq!(b.shapes,if material {3}else{0});
  assert_eq!(b.menus,if material {0}else{1});
  assert!(b.flat>=2);
 }
}
"""
pause=pause.replace('pub(super) fn paint','pub(super) fn paint')
with tempfile.TemporaryDirectory() as tmp:
 p=Path(tmp)/'test.rs';p.write_text(head+options+'}\nmod pause {use super::*; #[derive(Clone,Copy)] pub struct PauseInk {pub side:f32,pub panel:[f32;4],pub heading:[f32;4]} impl PauseInk {\n'+pause+'}}\nmod clone {use super::*; use super::ui::material::{self as m,ink};\n'+clone+'}\n'+tail)
 subprocess.run([str(rustc),'--edition=2024','--test',str(p),'-o',str(Path(tmp)/'test')],check=True)
 subprocess.run([str(Path(tmp)/'test')],check=True)
# Static guards cover behavior in actual caller, not just standalone chart.
screens=paths[1].parent.parent/'screens.rs'
s=screens.read_text();assert 'layout.ink.paint(batch, atlas, material)' in s
assert 'let material = cfg!(target_os = "android") && ui::material::enabled();' in s
c=paths[2].parent.parent/'dialogs.rs';s=c.read_text()
assert 'let material = dashboard && m::enabled();' in s
assert 'if dashboard {' in s and 'if !dashboard {' in s
assert 'clone_ink::chrome(batch, atlas, &open.dialog, &layout, material)' in s
assert 'batch.picture_handle(picture.clone(), x, y, width, height, u32::MAX);' in s
print('Caller gates and preserved camera path: OK')
