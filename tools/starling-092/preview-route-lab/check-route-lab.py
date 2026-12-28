"""Exercise actual Route Lab dialog entry/handler and layout classifier through isolated local fixtures.
   The account dashboard contributes the exact entry button; no game renderer or server starts."""
from pathlib import Path
import argparse, json, re, subprocess
p=argparse.ArgumentParser(); p.add_argument('--tree',required=True,type=Path); p.add_argument('--rustc',required=True); p.add_argument('--out',required=True,type=Path); o=p.parse_args()
tree=o.tree.resolve(); out=o.out.resolve(); out.mkdir(parents=True,exist_ok=True)
game=tree/'crates/sunrise-client-gameplay/src/game'
s=(game/'runtime/multiaccount_state.rs').read_text()
sim=(tree/'crates/sunrise-sim/src/dialog.rs').read_text()
ink=(game/'interface/dialogs/clone_ink.rs').read_text()
def function(s,n):
    m=re.search(r'\bfn '+n+r'\(',s); assert m,n
    start=s.index('{',m.end()); pos=start+1; depth=1
    while depth:
        depth += (s[pos]=='{') - (s[pos]=='}'); pos+=1
    return s[m.start():pos]
card=function(s,'show_multiaccount_account_dialog')
entry=re.search(r'actions\.push\(button\(text\("starling\.route_lab\.entry"\),\s*"starling:multiaccount_route_lab", serial, Some\(key\), page\)\);',card)
assert entry and card.count('starling:multiaccount_route_lab')==1
assert 'route_lab::Profiles' in s and 'mod route_lab;' in s
click=function(s,'multiaccount_dialog_click')
prefix, _=click.split('        match id {',1)
start=click.index('            "starling:multiaccount_route_lab" |')
end=click.index('            "starling:multiaccount_settings_group" |',start)
route=click[start:end]
assert 'commands.push' not in route and 'remote' not in route
renderer=(game/'interface/dialogs.rs').read_text()
assert 'let material = dashboard && m::enabled();' in renderer
assert 'if local { self.multiaccount_dialog_click(&id, payload.as_ref()); }' in renderer
assert 'clone_ink::supported(&open.dialog' in renderer
module=(game/'runtime/multiaccount_route_lab.rs').read_text()
keys=set(re.findall(r'"(starling\.route_lab\.\w+)"',s+module))
for lang in ['en_us','ru_ru']:
    doc=json.loads((tree/f'crates/sunrise-client/assets/sunrise/lang/{lang}.json').read_text())
    assert keys=={k for k in doc if k.startswith('starling.route_lab.')},lang
    for key in ['title','map','goal','result']: assert doc['starling.route_lab.'+key].count('%s')==1
print(f'Exact dashboard entry, overlay provenance/theme hooks, {len(keys)} RU/EN translation pairs verified.')
body=sim[sim.index('/// \x60CommonDialogData\x60'):sim.index('fn number(')]
h='''#![allow(dead_code, private_interfaces)]
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
#[derive(Clone, Debug, PartialEq)] struct Text(String, Vec<Text>, bool);
impl Text {
  fn translate(s:&str, args:&[Text])->Self{Self(s.to_string(),args.to_vec(),true)}
  fn literal(s:String)->Self{Self(s,vec![],false)}
  fn translation_key(&self)->Option<&str>{self.2.then_some(self.0.as_str())}
}
#[derive(Clone, Debug, PartialEq)] enum Tag{String(String),Compound(BTreeMap<String,Tag>)}
impl Tag{fn compound(v:Vec<(&str,Tag)>)->Self{Self::Compound(v.into_iter().map(|(k,v)|(k.to_owned(),v)).collect())}}
fn field(p:Option<&Tag>,key:&str)->Option<String>{if let Tag::Compound(map)=p?{if let Tag::String(s)=map.get(key)?{return Some(s.clone());}}None}
'''+body+'''
impl Dialog{'''+''.join(function(sim,n) for n in ['on_cancel','buttons','escape_button'])+'''}
#[derive(Clone)] struct Player(String);
impl Player{fn key(&self)->String{self.0.clone()} fn name(&self)->&str{&self.0}}
mod sunrise_client { pub mod accounts {
  pub fn profiles()->Vec<crate::Player>{["main","cloneA","cloneB"].map(|n|crate::Player(n.into())).to_vec()}
  pub fn player_key()->Option<String>{Some("main".into())}
}}
fn available_profiles(p:&[Player],a:Option<&str>)->Vec<Player>{p.iter().filter(|p|Some(p.name())!=a).cloned().collect()}
#[path='''+json.dumps(str(game/'runtime/multiaccount_route_lab.rs'))+'''] mod route_lab;
#[derive(Default)] struct Multi{route_lab:route_lab::Profiles, dashboard_refresh:bool,leader_key:Option<String>,leader:Option<u64>}
struct Session(u64);impl Session{fn serial(&self)->u64{self.0}}
struct Remote{session:Session}
#[derive(Default)]struct Client{multiaccount:Multi, multiaccount_background:bool,split_account_key:Option<String>,remote:Option<Remote>,multiaccount_transfer_serial:Option<u64>}
#[derive(Default)]struct Game{client:Client,shown:Option<Dialog>,is_external:bool,card:Option<String>}
impl Game{fn external_server(&self)->bool{self.is_external}fn replace_multiaccount_dialog(&mut self,_:Dialog)->bool{false}
fn show_local_parsed_dialog(&mut self,d:Dialog){ self.shown=Some(d); }}
mod state { use super::*;
'''+''.join(function(s,n) for n in ['text','payload','button'])+'''
pub(super) fn card_entry(key:&str,page:usize,serial:u64)->Button{let mut actions=Vec::new();'''+entry.group()+'''actions.pop().unwrap()}
impl Game{
'''+''.join(function(s,n) for n in ['show_multiaccount_route_lab','show_multiaccount_dialog_with_exit'])+'''
pub(super) '''+prefix+'''        match id {
'''+route+'''
            "starling:multiaccount_account" => { self.card=field(payload,"account"); self.shown=None; }
            _ => panic!("unexpected action"),
        }
    }
}}
fn id(b:&Button)->Option<&str>{match b.action.as_ref()?{Action::Static(Click::Custom{id,..})|Action::Custom{id,..}=>Some(id),_=>None}}
mod layout{
use super::*; const ADD:&str="starling:multiaccount_add";const AI_SETTINGS:&str="starling:multiaccount_ai_settings";
'''+''.join('pub(super) '+function(ink,n) for n in ['settings_actions','settings_sheet','actions_of','supported'])+'''
}
fn press(g:&mut Game,b:Button){let Some(Action::Static(Click::Custom{id,payload}))=b.action else{panic!("not a static local action")};g.multiaccount_dialog_click(&id,payload.as_ref());}
fn action(g:&Game,index:usize)->Button{g.shown.as_ref().unwrap().buttons()[index].clone()}
fn lines(g:&Game)->Vec<&Text>{g.shown.as_ref().unwrap().body.iter().filter_map(|b|if let Body::Message{contents,..}=b{Some(contents)}else{None}).collect()}
#[test]
fn dashboard_entry_map_goal_back_and_profiles(){
 let mut g=Game{is_external:true,..Default::default()};g.client.remote=Some(Remote{session:Session(19)});
 let card_a=state::card_entry("cloneA",3,19);
 assert!(!layout::settings_actions(&[card_a.clone()]));
 press(&mut g,card_a.clone());
 let screen=g.shown.as_ref().unwrap(); assert!(layout::settings_sheet(screen)); assert!(layout::supported(screen,220.,150.));
 assert_eq!(screen.title.0,"starling.route_lab.title");assert_eq!(screen.title.1[0].0,"cloneA");
 assert!(screen.inputs.is_empty()); assert_eq!(screen.buttons().len(),3);assert_eq!(screen.escape_button(),Some(2));
 assert_eq!(screen.on_cancel(),screen.buttons()[2].action.as_ref());
 assert_eq!(lines(&g)[2].0,"starling.route_lab.result"); assert_eq!(lines(&g)[2].1[0].0,"4");assert!(lines(&g)[3].0.starts_with("A3 → "));
 let map=action(&g,0);press(&mut g,map); assert_eq!(g.client.multiaccount.route_lab.get("cloneA").map,route_lab::Map::Divider);
 let goal=action(&g,1);press(&mut g,goal);assert_eq!(lines(&g)[2].0,"starling.route_lab.unreachable");
 assert_eq!(g.shown.as_ref().unwrap().title.1[0].0,"cloneA");
 let back=action(&g,2);press(&mut g,back);assert_eq!(g.card.as_deref(),Some("cloneA"));
 press(&mut g,state::card_entry("cloneB",3,19));assert_eq!(lines(&g)[2].0,"starling.route_lab.result");
 press(&mut g,card_a.clone());assert_eq!(lines(&g)[2].0,"starling.route_lab.unreachable");
 g.shown=None; // ordinary dialog closure leaves Multi/State untouched
 press(&mut g,card_a.clone());assert_eq!(lines(&g)[2].0,"starling.route_lab.unreachable");
 let map=action(&g,0);press(&mut g,map); assert_eq!(lines(&g)[2].0,"starling.route_lab.result");assert_eq!(lines(&g)[2].1[0].0,"8");
 // Old sessions, inactive/nonexistent keys and parked clients are rejected before opening/editing.
 for entry in [state::card_entry("cloneA",3,18),state::card_entry("main",3,19),state::card_entry("unknown",3,19)]{
   g.shown=None;press(&mut g,entry);assert!(g.shown.is_none());
 }
 g.client.multiaccount_background=true;press(&mut g,card_a.clone());assert!(g.shown.is_none());
 g.client.multiaccount_background=false;g.is_external=false;press(&mut g,card_a);assert!(g.shown.is_none());
}
'''
(out/'route_harness.rs').write_text(h)
subprocess.run([o.rustc,'--edition=2024','--test',out/'route_harness.rs','-o',out/'route-tests'],check=True)
subprocess.run([out/'route-tests'],check=True)

