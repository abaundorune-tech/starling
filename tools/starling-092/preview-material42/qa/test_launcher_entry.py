#!/usr/bin/env python3
"""Offline native route + persistence integration; not an Android/GPU/touch test."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from verify_upgrade import check

CROSS = r"""
#[test]
fn md3_cold_native_route() {
    let Ok(home) = std::env::var("QA_MD3_TEST_HOME") else {return};
    let home=std::path::PathBuf::from(home);
    let route=start(&home.join("private"), &home, false);
    assert!(matches!(route,Start::Launcher),"a setting may not launch Play");
    let expected = std::env::var("QA_MD3_EXPECT").unwrap()=="on";
    assert_eq!(ui::material::enabled(), expected);
    if let Ok(change)=std::env::var("QA_MD3_SET") {
        let new=change=="on";
        ui::material::persist(&home,new).unwrap();
        assert_eq!(ui::material::enabled(),new,"change must apply in the same process");
    }
}
"""
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('tree',type=Path)
    p.add_argument('verifier',type=Path,help='trusted Preview41 tools/starling-092/launcher-redesign/check_launcher.py')
    args=p.parse_args()
    tree=args.tree.resolve(); client=tree/'crates/sunrise-client'; launcher=client/'src/ha_launcher'
    module=tree/'crates/sunrise-client-render/src/ui/appearance.rs'
    spec=importlib.util.spec_from_file_location('p41_verifier',args.verifier); legacy=importlib.util.module_from_spec(spec); spec.loader.exec_module(legacy)
    legacy.verify_entry(tree/'packaging/android'); legacy.verify_language(client,launcher)
    page=(launcher/'launcher_pages.rs').read_text()
    check(re.search(r'SettingControl::Toggle\(\s*crate::ui::material::enabled\(\),\s*Action::ToggleMaterial3\)',page), 'No actual launcher toggle')
    check(re.search(r'Some\(Action::ToggleMaterial3\)\s*=>\s*\{[^}]*material::persist\(&self.home,\s*!material::enabled\(\)\)',page,re.S), 'Toggle not wired to common current+persist')
    for locale in ('en_us','ru_ru'):
        d=json.loads((client/'assets/sunrise/lang'/f'{locale}.json').read_text())
        for k in ('starling.appearance.md3', 'starling.appearance.md3.description'):
            check(isinstance(d.get(k),str) and d[k].strip() and d[k]!=k,f'Missing localized {locale}/{k}')
    with tempfile.TemporaryDirectory(prefix='starling-md3-route-') as td:
        tmp=Path(td); src=tmp/'probe.rs'; exe=tmp/'probe'; home=tmp/'home'; home.mkdir()
        # Compile the actual production module + start() implementation, linking the original
        # isolated account/catalog/display fixture from the pinned source's launcher verifier.
        code=('#[path='+json.dumps(str(module))+'] mod actual;\nmod ui {pub mod material {pub use crate::actual::{enabled,restore,persist};}}\n'
              +legacy.host_program(launcher,42)+'\n'+CROSS)
        src.write_text(code)
        env={k:v for k,v in os.environ.items() if not k.startswith('QA_MD3_')}; env['TMPDIR']=td
        subprocess.run([env.get('RUSTC','rustc'),'--edition=2024','--test','-A','unused_imports','-A','dead_code',src,'-o',exe],check=True,env=env)
        subprocess.run([exe,'--test-threads=1'],cwd=tmp,env=env,check=True)
        # An opaque neighboring file stands in for existing data; no real accounts are read.
        sentinel=home/'existing-profile.fixture'; sentinel.write_bytes(b'old profile data\0unchanged')
        for expect,change in [('on','off'),('off',None),('off','on'),('on',None)]:
            e={**env,'QA_MD3_TEST_HOME':str(home),'QA_MD3_EXPECT':expect}
            if change:e['QA_MD3_SET']=change
            subprocess.run([exe,'--exact','md3_cold_native_route','--test-threads=1'],cwd=tmp,env=e,check=True,stdout=subprocess.DEVNULL)
            assert sentinel.read_bytes()==b'old profile data\0unchanged'
        check((home/'starling-material3').read_bytes()==b'on\n', 'Unexpected settings serialization')
    print('PASS: real launcher start + preference code: fresh default, immediate off/on, retained across four independent process launches; adjacent fixture unchanged. UI hit targets and rendered classic pixels require device.')
if __name__=='__main__':main()
