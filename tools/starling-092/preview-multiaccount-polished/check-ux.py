from pathlib import Path
import argparse, json, os, re, shutil, subprocess
a=Path(__file__).resolve().parent
parser=argparse.ArgumentParser(description='Exercise the native settings and reset dialog methods against isolated game/account fixtures.')
parser.add_argument('--tree', required=True, type=Path, help='A complete checkout with the UX patch already applied')
parser.add_argument('--rustc', help='Path to rustc, or a PATH command')
parser.add_argument('--out', type=Path, default=a, help='Scratch directory for the generated harness/binary')
opt=parser.parse_args()
source=opt.tree.resolve()
effective=source
work=opt.out.resolve(); work.mkdir(exist_ok=True,parents=True)
root=Path('crates/sunrise-client-gameplay/src/game/runtime')
s=(effective/root/'multiaccount_state.rs').read_text(); sim=(source/'crates/sunrise-sim/src/dialog.rs').read_text()
def func(s,name):
    m=re.search(r'\bfn '+name+r'\(',s); assert m, name
    start=s.index('{',m.end()); k=start+1; depth=1
    while depth:
        depth += (s[k]=='{') - (s[k]=='}'); k+=1
    return s[m.start():k]
body=sim[sim.index('/// `CommonDialogData`'):sim.index('fn number(')]
out='''#![allow(dead_code,private_interfaces)]
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::collections::{VecDeque,BTreeMap};
use std::sync::OnceLock;
static HOME: OnceLock<PathBuf> = OnceLock::new();
#[derive(Clone,Debug,PartialEq)] pub struct Text(String, Vec<Text>);
impl Text { fn translate(s:&str,args:&[Text])->Self{Self(s.to_string(),args.to_vec())} fn literal(s:String)->Self{Self(s,vec![])} }
#[derive(Clone,Debug,PartialEq)] pub enum Tag {String(String), Compound(BTreeMap<String,Tag>)}
impl Tag {fn compound(v: Vec<(&str,Tag)>)->Self{Self::Compound(v.into_iter().map(|(k,v)|(k.to_owned(),v)).collect())}}
fn field(p:Option<&Tag>,key:&str)->Option<String>{if let Tag::Compound(map)=p? {if let Tag::String(s)=map.get(key)?{return Some(s.clone());}}None}
'''+body+'''
impl Dialog {'''+''.join(func(sim,n) for n in ['on_cancel','escape_button','buttons'])+'''}
#[derive(Clone,Debug)] struct Player(String);
impl Player { fn key(&self)->String{self.0.clone()} fn name(&self)->&str{&self.0} }
mod sunrise_client { pub mod accounts { pub fn profiles()->Vec<crate::Player>{["main","clone1","clone2"].map(|x|crate::Player(x.into())).to_vec()} pub fn player_key()->Option<String>{Some("main".into())} } }
fn available_profiles(p:&[Player],active:Option<&str>)->Vec<Player>{p.iter().filter(|p|Some(p.name())!=active).cloned().collect()}
mod multiaccount_session { use super::*; pub fn account_options(key:&str)->std::io::Result<PathBuf>{Ok(HOME.get().unwrap().join(key).join("options.txt"))} }
#[path='''+json.dumps(str(source/root/'multiaccount_visual.rs'))+'''] mod multiaccount_visual;
#[derive(Default)]struct Multi {dashboard_refresh:bool,commands:VecDeque<Command>}
enum Command{RefreshVisualPreferences{key:String,leader:u64}}
#[derive(Default)]struct Client{multiaccount:Multi}
#[derive(Default)]struct Game{client:Client,shown:Option<Dialog>}
impl Game {fn show_local_parsed_dialog(&mut self,d:Dialog){self.shown=Some(d);} fn replace_multiaccount_dialog(&mut self,_d:Dialog)->bool{false} fn chat_line(&mut self,_t:Text){}}
mod state {use super::*;
'''+''.join(func(s,n) for n in ('text','payload','button','section_label','section_payload'))+'''
impl Game {
'''+''.join('pub(super) '+func(s,n) for n in ('show_multiaccount_visual_dialog','review_multiaccount_settings_reset','show_multiaccount_settings_form','show_multiaccount_actions_dialog','show_multiaccount_dialog_with_exit'))+'''
pub(super) fn route_visual_only(&mut self, id:&str, payload:Option<&Tag>,serial:u64){match id {'''+s[s.index('            "starling:multiaccount_visual" | "starling:multiaccount_visual_fov"'):s.index('            "starling:multiaccount_navigation" | "starling:multiaccount_navigation_stop"')]+'''
_ => {panic!("unexpected route {id}")}, } }
} }
'''
out+=r'''
fn action(b:&Button)->(&str,&Tag){match b.action.as_ref().unwrap(){Action::Static(Click::Custom{id,payload:Some(p)})=>(id,p),Action::Custom{id,additions:Some(p)}=>(id,p),_=>panic!()}}
fn id(b:&Button)->Option<&str>{Some(match b.action.as_ref()?{Action::Static(Click::Custom{id,..})|Action::Custom{id,..}=>id.as_str(),_=>return None})}
fn assert_scope(b:&Button){let (_,p)=action(b);assert_eq!(field(Some(p),"account").as_deref(),Some("clone1"));assert_eq!(field(Some(p),"page").as_deref(),Some("2"));assert_eq!(field(Some(p),"session").as_deref(),Some("19"))}
fn press(g:&mut Game,b:&Button){let(a,p)=action(b); g.route_visual_only(a,Some(p),19)}
fn args(t:&Text)->Vec<&str>{t.1.iter().map(|i|i.0.as_str()).collect()}
#[test]
fn entry_point_flow(){
 use multiaccount_visual::{Section,Preferences,save,load,path};
 let scratch=std::env::temp_dir().join(format!("starling-ux-test-{}",std::process::id()));
 assert!(!scratch.exists()); std::fs::create_dir(&scratch).unwrap(); HOME.set(scratch.clone()).unwrap();
 for k in ["clone1","clone2"]{std::fs::create_dir(scratch.join(k)).unwrap();}
 let opt=multiaccount_session::account_options("clone1").unwrap(); let other=multiaccount_session::account_options("clone2").unwrap();
 let p=Preferences{fov:Some(90),invert_x:Some(true),subtitles:Some(false),..Default::default()};
 save(&opt,p).unwrap(); save(&other,p).unwrap(); let raw=std::fs::read(path(&opt)).unwrap();
 let mut g=Game::default(); g.show_multiaccount_visual_dialog("clone1",2,19);
 let d=g.shown.take().unwrap(); let Body::Message{contents,..}=&d.body[1] else{panic!()};
 assert_eq!(args(contents),["3","13"]);
 let btns=d.buttons(); let sections: Vec<_>=btns.iter().filter(|b|id(b)==Some("starling:multiaccount_settings_group")).collect();
 assert_eq!(sections.len(),3); for (b,(_,tot)) in sections.iter().zip([("camera","3"),("controls","5"),("hud","5")]){assert_eq!(&args(&b.label)[1..],["1",tot]);assert_scope(b);}
 let reset=btns.iter().find(|b|id(b)==Some("starling:multiaccount_visual_reset")).unwrap(); assert_scope(reset);
 press(&mut g,reset); let review=g.shown.take().unwrap();
 assert_eq!(std::fs::read(path(&opt)).unwrap(),raw); assert!(g.client.multiaccount.commands.is_empty());
 let Kind::Confirmation{yes,no}=&review.kind else{panic!("missing confirmation")};
 assert!(yes.width+8+no.width<=200);assert_eq!(review.on_cancel(),no.action.as_ref()); assert_eq!(review.escape_button(),Some(1)); assert_scope(yes); assert_scope(no);
 assert_eq!(id(no),Some("starling:multiaccount_visual")); assert_eq!(id(yes),Some("starling:multiaccount_visual_reset_confirm"));
 press(&mut g,no);assert_eq!(load(&opt).unwrap(),p);assert!(g.client.multiaccount.commands.is_empty());
 for section in Section::ALL {
   g.show_multiaccount_settings_form("clone1",2,19,section); let dlg=g.shown.take().unwrap();
   assert_eq!(dlg.inputs.len(),2*section.fields().len());assert_eq!(dlg.buttons().len(),2);
   let save=dlg.buttons()[0];let cancel=dlg.buttons()[1];assert_scope(save);assert_scope(cancel);
   assert!(matches!(&save.action,Some(Action::Custom{id,..}) if id=="starling:multiaccount_settings_save"));
   assert!(matches!(&cancel.action,Some(Action::Static(Click::Custom{id,..})) if id=="starling:multiaccount_visual"));
   assert_eq!(cancel.label.0,"gui.cancel");assert_eq!(dlg.on_cancel(),cancel.action.as_ref());assert_eq!(dlg.escape_button(),Some(1)); 
   press(&mut g,cancel);assert_eq!(std::fs::read(path(&opt)).unwrap(),raw);assert!(g.client.multiaccount.commands.is_empty());
 }
 press(&mut g,yes);assert_eq!(load(&opt).unwrap(),Preferences::default());assert_eq!(load(&other).unwrap(),p);assert_eq!(g.client.multiaccount.commands.len(),1);
 let dlg=g.shown.take().unwrap();assert!(dlg.buttons().iter().all(|b|id(b)!=Some("starling:multiaccount_visual_reset")));
 std::fs::write(path(&opt),"malformed").unwrap();g.show_multiaccount_visual_dialog("clone1",2,19);
 let bad=g.shown.take().unwrap();let recover=bad.buttons().into_iter().find(|b|id(b)==Some("starling:multiaccount_visual_reset")).unwrap();
 press(&mut g,recover);let dlg=g.shown.take().unwrap();let Kind::Confirmation{yes,..}=&dlg.kind else{panic!()};
 assert_eq!(std::fs::read(path(&opt)).unwrap(),b"malformed");press(&mut g,yes);assert_eq!(load(&opt).unwrap(),Preferences::default());
 for k in ["main","unknown"] {g.shown=None;g.show_multiaccount_visual_dialog(k,0,1);assert!(g.shown.is_none());g.show_multiaccount_settings_form(k,0,1,Section::Camera);assert!(g.shown.is_none());}
 std::fs::remove_dir_all(scratch).unwrap();
}
'''
for l in ['en_us','ru_ru']:
    loc=json.loads((effective/f'crates/sunrise-client/assets/sunrise/lang/{l}.json').read_text()); ks={k for k in loc if k.startswith('starling.multiaccount.ux_')}; assert set(re.findall(r'"(starling\.multiaccount\.ux_\w+)"',s))==ks; assert len(ks)==7
    for k,n in [('ux_profile_count',2),('ux_section_count',3),('ux_reset_scope',1)]:assert loc['starling.multiaccount.'+k].count('%s')==n
h=work/'harness.rs'; h.write_text(out); rustc=opt.rustc or os.getenv('RUSTC') or shutil.which('rustc') or 'rustc'
subprocess.run([rustc,'--edition=2024','--test',h,'-o',work/'check'],check=True);subprocess.run([work/'check','--test-threads=1'],check=True)
