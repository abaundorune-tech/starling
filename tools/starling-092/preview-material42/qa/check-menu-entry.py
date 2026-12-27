"""Execute the actual Preview main_buttons and footer_slot, isolating assets/network from geometry."""
import pathlib, os, subprocess, sys, tempfile
source=pathlib.Path(sys.argv[1]).resolve()
rustc=sys.argv[2] if len(sys.argv)>2 else "rustc"
base=source/'crates/sunrise-client/src/title'
s=(base/'preset_buttons.rs').read_text()
def get_func(name):
    start=s.index('fn '+name+'(')
    op=s.index('{',start); e=op+1; depth=1
    while depth:
        depth+=(s[e]=='{')-(s[e]=='}'); e+=1
    return s[start:e]
rs="""
mod ui { pub mod material {
    static ON: std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(true);
    pub fn enabled()->bool { ON.load(std::sync::atomic::Ordering::Relaxed) }
    pub fn set(b:bool) { ON.store(b,std::sync::atomic::Ordering::Relaxed) }
} }
mod net { pub fn joins_friends()->bool { false } }
mod lang { pub fn get(k:&str)->String{k.to_owned()} }
mod title {
    struct Text;
    impl Text { fn translate(_: &str,_:&[()])->Self { Text } }
    struct Button { x:f32,y:f32,w:f32,text:Option<Text>,icon:Option<(&'static str,f32)>,id:u8,enabled:bool }
    fn button(x:f32,y:f32,w:f32,_:&str,enabled:bool,id:u8)->Button { Button{x,y,w,text:None,icon:None,id,enabled} }
    fn button_tr(x:f32,y:f32,w:f32,_:&str,l:&str,enabled:bool,id:u8)->Button {button(x,y,w,l,enabled,id)}
    use crate::lang;
    struct Added; impl Added{fn label(&self)->&'static str {"mod.something"}}
    struct Title { allows_multiplayer:bool,extra:usize }
    #[path="__PATH__"] mod material_layout;
    impl Title {
        fn added_buttons(&self,_:f32)->Vec<(u8,Added)> { (0..self.extra).map(|i|(110+i as u8,Added)).collect() }
        __FUNCS__
    }
    #[test] fn native_main_menu_entry() {
        for (w,h,extra) in [(240.,320.,1),(320.,180.,0),(490.,114.,0),(852.,393.,4)] {
            let title=Title{allows_multiplayer:false,extra:extra};
            crate::ui::material::set(false);
            let stock=title.main_buttons(w,h);
            assert_eq!(stock[0].w,200.);
            assert_eq!(stock[0].x, (w/2.).floor()-100.);
            crate::ui::material::set(true);
            let modern=title.main_buttons(w,h);
            assert_ne!(stock[0].w,modern[0].w);
            assert_eq!(stock.iter().map(|b|(b.id,b.enabled)).collect::<Vec<_>>(),modern.iter().map(|b|(b.id,b.enabled)).collect::<Vec<_>>());
            for(i,b)in modern.iter().enumerate() {
                assert!(b.x>=0. && b.y>=0. && b.x+b.w<=w && b.y+20.<=h-10.);
                for oth in &modern[..i] {assert!(b.x+b.w<=oth.x || oth.x+oth.w<=b.x || b.y+20.<=oth.y || oth.y+20.<=b.y);}
            }
        }
    }
}
"""
rs=rs.replace('__PATH__',str(base/'material_layout.rs')).replace('__FUNCS__',get_func('main_menu_top')+'\n'+get_func('main_buttons'))
with tempfile.TemporaryDirectory() as d:
    p=pathlib.Path(d)/'menu.rs';p.write_text(rs)
    exe=str(p.with_suffix(''))
    subprocess.run([rustc,'--edition=2024','-Aexplicit_builtin_cfgs_in_flags','--cfg','target_os="android"','--test',str(p),'-o',exe],check=True)
    subprocess.run([exe,'--test-threads=1'],check=True)
