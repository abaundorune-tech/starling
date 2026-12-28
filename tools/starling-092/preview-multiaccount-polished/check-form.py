#!/usr/bin/env python3
"""Repeatable source-slice regression test; no Android UI, network, Gradle or APK.
Usage: python3 check.py PREPARED_SOURCE RUSTC [OUT_DIR]
Uses actual Action::click, widget encoding, form creation / decoding and apply_group.
Only the text/NBT representation, number rendering and external game shell are fixtures.
"""
from pathlib import Path
import subprocess,sys,re,hashlib
src=Path(sys.argv[1]).resolve(); rustc=sys.argv[2]; out=Path(sys.argv[3] if len(sys.argv)>3 else '.').resolve()
game=src/'crates/sunrise-client-gameplay/src/game'
vis=game/'runtime/multiaccount_visual.rs'
state=(game/'runtime/multiaccount_state.rs').read_text()
dialog=(src/'crates/sunrise-sim/src/dialog.rs').read_text()
surface=(game/'interface/dialogs.rs').read_text()
ink=(game/'interface/dialogs/clone_ink.rs').read_text()
def between(s,a,b):
    i=s.index(a); return s[i:s.index(b,i+len(a))]
checks={}
def ck(k,b):
    assert b,k;checks[k]='pass'
form=between(state,'fn show_multiaccount_settings_form','fn show_multiaccount_navigation_dialog')
dispatch=between(state,'fn multiaccount_dialog_click','"starling:multiaccount_visual" |')
sit=between(state,'fn show_multiaccount_actions_dialog','fn show_follow_target_dialog')
builder=between(form,'let mut inputs = Vec::new();','let body =')
ck('profile card opens overview','"starling:multiaccount_visual"' in state[:state.index('fn show_multiaccount_visual_dialog')])
ck('overview passes all three group ids',('visual::Section::ALL.map(|section|' in state and 'for (section, count, total) in counts' in state) and 'Some(section_payload(serial, key, page, section))' in state)
ck('save merges; Back does not','Some(Action::Custom { id: "starling:multiaccount_settings_save"' in form and '"starling:multiaccount_visual", serial, Some(key), page)' in form and 'Action::Static(Click::Custom' in between(state,'fn button(','fn section_label'))
ck('strict local origin before dialog is closed',surface.index('let local = self.client.dialogs.0.open.as_ref().is_some_and(|open| open.local)')<surface.index('let open = self.client.dialogs.0.open.take();',surface.index('fn run_dialog_action'))<surface.index('if local { self.multiaccount_dialog_click'))
ck('session and profile checked before storing',dispatch.index('if current != Some(serial)')<dispatch.index('if !available_profiles')<dispatch.index('visual::load(&file)')<dispatch.index('p.apply_group(section')<dispatch.index('visual::save(&file, p)')<dispatch.index('if saved {')<dispatch.index('Command::RefreshVisualPreferences'))
ck('pressing a checkbox only edits local dialog state','*b = !*b;' in surface and 'let click = d.buttons()[index]' in surface)
ck('local layout exposes range/check/cycle',all('body.push(Part::'+a+' { input, rect })' in ink for a in ['Check','Slider','Cycle']))
ck('widget hit locations map to original action index','index: actions.len(), rect: done' in ink and 'Some(index) == pinned' in ink and 'footer.push(Part::Button { index, rect })' in ink)
ck('form not eligible for periodic list/card refresh','"starling:multiaccount_select"' not in form and '"starling:multiaccount_add"' not in form)
ck('pinned cancel and Escape use static overview without submitting','let cancel = button(text("gui.cancel"), "starling:multiaccount_visual", serial, Some(key), page)' in form and 'body, actions, inputs, cancel)' in form and 'exit: Some(exit)' in sit and 'exit.as_ref().and_then(|b| b.action.as_ref())' in dialog)
ck('initial reset only opens review','if id == "starling:multiaccount_visual_reset" {' in state and 'self.review_multiaccount_settings_reset(&key, page, serial, account.name());\n                    return;' in state and '"starling:multiaccount_visual_reset_confirm" => Some(Choice::Inherit)' in state)
print('Static wiring:',len(checks), 'passed:', '; '.join(checks),flush=True)
# The remaining test uses the algorithms exactly as checked out, not reimplemented.
preamble=r'''#![allow(dead_code,private_interfaces,unused_imports)]
#[derive(Clone,Debug,Default,PartialEq)] struct Text;
impl Text { fn translate(_: &str,_:&[Text])->Self{Self} }
fn text(_:&str)->Text{Text}
#[derive(Clone,Debug,PartialEq,PartialOrd,Eq,Ord)] struct Utf(String);
impl Utf{fn to_string(&self)->Result<String,()>{Ok(self.0.clone())}}
impl From<&str> for Utf{fn from(s:&str)->Self{Self(s.into())}}
#[derive(Clone,Debug,PartialEq)] enum Tag{Byte(i8),Float(u32),String(Utf),Compound(std::collections::BTreeMap<Utf,Tag>)}
impl Tag{
 fn compound(xs:Vec<(&str,Tag)>)->Self{Self::Compound(xs.into_iter().map(|(k,v)|(k.into(),v)).collect())}
 fn get(&self,k:&str)->Option<&Tag>{if let Self::Compound(map)=self {map.get(&k.into())} else {None}}
}
fn number_string(f:f32)->String{f.to_string()}
'''
code=preamble+'\n#[path="'+str(vis)+'"] mod multiaccount_visual;\n'+between(dialog,'#[derive(Clone, Debug, PartialEq)]\npub enum Action','/// `DialogBody`')+between(dialog,'#[derive(Clone, Debug)]\npub struct Input','fn number(t:')+between(dialog,'impl Action {','impl Control {')+between(dialog,'impl Control {','    /// The text on a cycle')+between(dialog,'    pub fn substitution','/// `SliderImpl.valueToString`')+'''
mod wire{
use super::*;
'''+between(state,'fn section_payload','fn view_button').replace('fn form_value','pub(super) fn form_value').replace('fn section_payload','pub(super) fn section_payload')+'''
}
use multiaccount_visual::{self as visual, Preferences, Field, Section, FormValue, Kind as FormKind};
fn inputs(prefs:Preferences,section:Section)->Vec<Input>{
'''+builder.replace(' _ => return,',' _ => panic!("invalid field/form value pair"),')+'\ninputs\n}\n'
code+=r'''
fn click(section:Section, ins:&[Input], vs:&[InputValue],save:bool)->(String,Tag) {
 let meta=wire::section_payload(987,"clone:B",7,section);
 let action= if save{ Action::Custom{id:"starling:multiaccount_settings_save".into(), additions:Some(meta)} }
 else {Action::Static(Click::Custom{id:"starling:multiaccount_visual".into(),payload:Some(meta)})};
 let Some(Click::Custom{id,payload:Some(t)})=action.click(ins,vs) else{panic!()};(id,t)
}
fn value(prefs:Preferences,section:Section,tag:&Tag)->Option<Preferences>{
 prefs.apply_group(section,|f|wire::form_value(Some(tag),f))
}
fn main(){
 let mut valid_values=0; let mut combinations=0; let mut invalid=0; let mut omissions=0;
 for section in Section::ALL{
  let fields=section.fields();let p=Preferences::default();
  let ins=inputs(p,section);let vs:Vec<_>=ins.iter().map(|i|i.control.initial()).collect();
  assert_eq!(ins.len(),2*fields.len());let (_,tag)=click(section,&ins,&vs,true);
  assert_eq!(value(p,section,&tag),Some(p));
  for (k,v) in [("section",section.id()),("session","987"),("page","7"),("account","clone:B")] {
   assert_eq!(tag.get(k),Some(&Tag::String(v.into()))); }
  let (back, no_inputs)=click(section,&ins,&vs,false);assert_eq!(back,"starling:multiaccount_visual");
  for i in &ins{assert!(no_inputs.get(&i.key).is_none());}
  for mask in 0..(1usize<<fields.len()){
   let mut vs=vs.clone(); for (j,f) in fields.iter().enumerate(){let inherit=mask&(1<<j)!=0;
    vs[2*j]=InputValue::Bool(inherit);assert_eq!(ins[2*j+1].key,f.id());}
   let (_,tag)=click(section,&ins,&vs,true);let saved=value(p,section,&tag).unwrap();
   for (j,f) in fields.iter().enumerate(){assert_eq!(f.read(saved),if mask&(1<<j)==0{Some(f.inherited_default())}else{None});}
   let ins2=inputs(saved,section);let vs2:Vec<_>=ins2.iter().map(|i|i.control.initial()).collect();
   assert_eq!(value(saved,section,&click(section,&ins2,&vs2,true).1),Some(saved));combinations+=1;
  }
  for (j,&f) in fields.iter().enumerate(){
   let mut vs=vs.clone();vs[2*j]=InputValue::Bool(false);
   let samples:Vec<_>=match f.kind(){
    FormKind::Range{min,max,step,..}=>(min..=max).step_by(step as usize).map(|n|(InputValue::Slider(f32::from(n-min)/f32::from(max-min)),FormValue::Number(f32::from(n)))).collect(),
    FormKind::Toggle{..}=>vec![(InputValue::Bool(false),FormValue::Toggle(false)),(InputValue::Bool(true),FormValue::Toggle(true))],
    FormKind::Indicator=>(0..=2).map(|n|(InputValue::Option(n),FormValue::Indicator(n as u8))).collect(),
   };
   for (iv,expected) in samples{vs[2*j+1]=iv;let (_,tag)=click(section,&ins,&vs,true);let saved=value(p,section,&tag).unwrap();
    assert_eq!(f.read(saved),Some(expected));let reload=inputs(saved,section);let rv:Vec<_>=reload.iter().map(|i|i.control.initial()).collect();
    assert_eq!(value(saved,section,&click(section,&reload,&rv,true).1),Some(saved));valid_values+=1;}
   for key in [f.id().to_string(),format!("inherit_{}",f.id())]{let mut tag=tag.clone();if let Tag::Compound(m)=&mut tag{m.remove(&key.as_str().into());}assert_eq!(value(p,section,&tag),None);omissions+=1;}
   for (key,t) in [(f.id().to_string(),match f.kind(){
    FormKind::Range{..}=>Tag::Float(f32::NAN.to_bits()), FormKind::Toggle{..}=>Tag::Byte(9),FormKind::Indicator=>Tag::String("3".into())}), (format!("inherit_{}",f.id()),Tag::Byte(-1))]{
    let mut tag=tag.clone();if let Tag::Compound(m)=&mut tag{m.insert(key.as_str().into(),t);}assert_eq!(value(p,section,&tag),None);invalid+=1;
   }
  }
  assert_eq!(value(p,section,&click(section,&ins,&vs[..vs.len()-1],true).1),None);
 }
 // Add physical disk persistence to the fixture without relying on a game account.
 let folder=std::env::args().nth(1).unwrap(); let a=std::path::Path::new(&folder).join("clone-A");
 let b=std::path::Path::new(&folder).join("clone-B"); std::fs::create_dir_all(&a).unwrap(); std::fs::create_dir_all(&b).unwrap();
 let a=a.join("options.txt");let b=b.join("options.txt");let defaults=Preferences::default();
 visual::save(&a,defaults).unwrap();visual::save(&b,defaults).unwrap();
 let mut before=defaults;
 for section in Section::ALL {
   let fields=section.fields();let ins=inputs(before,section);let mut vs:Vec<_>=ins.iter().map(|i|i.control.initial()).collect();
   for j in 0..fields.len(){vs[2*j]=InputValue::Bool(false);}
   let (_,draft)=click(section,&ins,&vs,true);let saved=value(visual::load(&a).unwrap(),section,&draft).unwrap();
   visual::save(&a,saved).unwrap();
   assert_eq!(visual::load(&a).unwrap(),saved);assert_eq!(visual::load(&b).unwrap(),defaults);
   for other in Section::ALL {if other!=section{for f in other.fields(){assert_eq!(f.read(saved),f.read(before));}}}
   let (_cancel,cancel_tag)=click(section,&ins,&vs,false);
   assert!(fields.iter().all(|f|cancel_tag.get(f.id()).is_none()));
   assert_eq!(visual::load(&a).unwrap(),saved);
   before=saved;
 }
 println!("On-disk: 3 sequential section submissions; each source-decoded/saved to clone A, reread, validated other sections and independent clone B; Cancel has no form inputs or effect.");
 println!("Native form slices: {} slider/toggle/option values (save and reopen), {} inheritance masks, {} missing-field rejection cases, {} malformed-field rejections; all passed.",valid_values,combinations,omissions,invalid);
}
'''
out.mkdir(exist_ok=True,parents=True);f=out/'source-form.rs';f.write_text(code)
subprocess.run([rustc,'--edition=2024',str(f),'-o',str(out/'check-source-form')],check=True)
subprocess.run([str(out/'check-source-form'),str(out/'profiles')],check=True)

