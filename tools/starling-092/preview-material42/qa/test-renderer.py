#!/usr/bin/env python3
"""Compile the shipped Material render module, not a rewrite, against a recording HUD backend.
Usage: python3 test-renderer.py path/to/crates/sunrise-client-render/src/ui.rs path/to/rustc
No GPU or Android device needed. Full crate build is a separate integration check.
"""
import subprocess,sys,tempfile
from pathlib import Path
src=Path(sys.argv[1]).read_text();start=src.index('pub mod material {');end=src.index('\n/// Extra visual/narration',start)
module=src[start:end]
preamble=r"""
#![allow(dead_code)]
#[derive(Default)] pub struct HudAtlas;
#[derive(Default)] pub struct HudBatch { pub coords: Vec<([[f32;2];4],u32)> }
impl HudBatch {
 pub fn fill(&mut self,_:&HudAtlas,x:f32,y:f32,w:f32,h:f32,c:u32) {
     assert!(w>=0.0 && h>=0.0); self.coords.push(([[x,y],[x+w,y],[x+w,y+h],[x,y+h]],c));
 }
 pub fn fill_quad(&mut self,_:&HudAtlas, q:[[f32;2];4], c:u32) { self.coords.push((q,c)); }
}
pub const fn rgba(r:u8,g:u8,b:u8,a:u8)->u32 {u32::from_le_bytes([r,g,b,a])}
mod widgets {pub fn scale_abgr_alpha(c:u32,a:f32)->u32{ ((c>>24) as f32*a).round() as u32<<24 | (c&0xffffff) }}
mod hud_overlays {pub fn now_ms()->i64 {0}}
pub struct ButtonVisualState {pub active:bool, pub hovered:bool, pub focused:bool}
"""
preamble=preamble.replace('((c>>24) as f32*a).round() as u32<<24','(((c>>24) as f32*a).round() as u32)<<24')
harness=r"""
#[cfg(test)] mod paint_tests {
 use super::*;
 #[test] fn all_controls_stay_inside_shared_hit_geometry() {
   use material::Button::*;
   for kind in [Filled,Tonal,Outlined,Error,Switch(false),Switch(true),InkPrimary,InkTonal,InkSoft,InkError,InkSwitch(false),InkSwitch(true)] {
    for (w,h) in [(0.0,0.0),(3.0,6.0),(18.0,15.0),(90.0,32.0),(240.0,64.0)] {
     for focused in [false,true] { for active in [false,true] {
      let mut b=HudBatch::default(); let x=37.0; let y=13.0;
      material::button(&mut b,&HudAtlas,[x,y,w,h],kind,ButtonVisualState{active,hovered:false,focused},0.5);
      assert!(b.coords.len()<=78,"{kind:?}: excessive geometry");
      for (quad,ink) in &b.coords {
       assert_eq!(ink>>24,128);
       for [px,py] in quad { assert!(px.is_finite() && py.is_finite());
        assert!(*px>=x-0.001 && *px<=x+w+0.001 && *py>=y-0.001 && *py<=y+h+0.001, "{kind:?} {w}x{h} {px}:{py}");
       }
      }
      if w>0.0 && h>0.0 { assert!(!b.coords.is_empty()) }
     }}
    }
   }
 }
 #[test] fn pure_shape_budget_and_focus_ring() {
  let mut b=HudBatch::default(); let a=HudAtlas;
  material::shape(&mut b,&a,[3.0,5.0,80.0,20.0],7.0,0xff00ffff);
  assert_eq!(b.coords.len(),13);
  b.coords.clear();
  material::button(&mut b,&a,[3.0,5.0,80.0,20.0],material::Button::Filled,ButtonVisualState{active:true,hovered:false,focused:true},1.0);
  assert!(b.coords.iter().any(|(_,c)|*c==material::color(material::ink::SECONDARY)));
  assert!(b.coords.iter().any(|(_,c)|*c==material::color(material::SURFACE)));
 }
}
"""
with tempfile.TemporaryDirectory() as tmp:
 p=Path(tmp)/'renderer.rs'
 appearance=Path(sys.argv[1]).resolve().parent/'ui/appearance.rs'
 appearance_decl='\n#[path = '+__import__('json').dumps(str(appearance))+'] mod appearance;\n'
 p.write_text(preamble+appearance_decl+module+harness)
 rustc=str(Path(sys.argv[2]).resolve())
 subprocess.run([rustc,'--edition=2024','--test',str(p),'-o',tmp+'/test'],check=True)
 subprocess.run([tmp+'/test'],check=True)
