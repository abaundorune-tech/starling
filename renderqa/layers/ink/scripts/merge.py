#!/usr/bin/env python3
"""Replay reviewed Starling in-game Ink overlays without ever writing to the original source."""
from hashlib import file_digest,sha256
from pathlib import Path
import tempfile,sys,subprocess,shutil,json,os
BASE='505ec9a8d9f1fe7e5bd2bb5ce0a0e77cf706aae429382addb4ccb962a4f8fd7f'
PREFIX='crates/sunrise-client'
ALLOW={PREFIX+s+'.rs' for s in (
 '-gameplay/src/game/interface/screen_build','-gameplay/src/game/interface/screens/starling','-gameplay/src/game/interface/screens',
 '-gameplay/src/game/interface/dialogs','-gameplay/src/game/interface/dialogs/clone_ink',
 '-render/src/ui','-render/src/hud/atlas_pack','-render/src/hud/atlas_pack/starling_bar',
 '-render/src/options_ui','-render/src/options_ui/layout','-render/src/options_ui/draw','-render/src/options_ui/ink',
 '-render/src/android_controls/editor','/src/android_control_ui','/src/android_editor_dock'
)}
ALLOW.update('crates/starling-platform/assets/lang/'+code+'.json' for code in ('ru_ru','en_us'))
def digest(path):
 with path.open('rb') as f:return file_digest(f,'sha256').hexdigest()
def tree(src):
 result={}; h=sha256()
 for p in sorted(src.rglob('*'),key=lambda p:p.relative_to(src).as_posix()):
  r=p.relative_to(src); k=r.as_posix()
  if '.git' in r.parts or 'target' in r.parts:continue
  if p.is_symlink():kind,v='link',os.readlink(p)
  elif p.is_file():kind,v='file',digest(p)
  else:continue
  h.update((json.dumps([k,kind,v],ensure_ascii=True,separators=(',',':'))+'\n').encode())
  result[k]=v
 return h.hexdigest(),result
def run(cwd,*args):
 return subprocess.run(['git','-C',str(cwd),'apply',*args],check=True,stdout=subprocess.PIPE,text=True).stdout
def apply(dst,p,rev=False):
 args=(['--reverse'] if rev else [])+['--whitespace=error',str(p)]
 run(dst,'--check',*args);run(dst,*args)
def main():
 if len(sys.argv)<4:sys.exit('usage: merge.py BASE PREPARED_PATCH_DIRECTORY NEW_OUTPUT [EXPECTED_MANIFEST.json]')
 src,pd,dst=map(lambda s:Path(s).resolve(),sys.argv[1:4])
 if dst.exists() or dst.is_relative_to(src) or dst.with_name(dst.name+'.fork').exists():sys.exit('New output directory required, separate from base')
 initial,old=tree(src)
 if initial!=BASE:sys.exit('Unrecognized Starling source: '+initial)
 patches=sorted(pd.glob('*.patch'))
 if len(patches)!=6:sys.exit('Six patches required')
 rows=[];touched=set()
 for p in patches:
  lines=run(src,'--numstat',str(p)).strip().splitlines(); paths=[s.split('\t')[-1] for s in lines]
  if not set(paths)<=ALLOW:sys.exit('Unexpected patch paths: '+str(set(paths)-ALLOW))
  touched.update(paths)
  rows.append(dict(file=p.name,sha256=digest(p),bytes=p.stat().st_size,paths=paths))
 if len(sys.argv)>4:
  want=json.loads(Path(sys.argv[4]).read_text())
  if want['patches']!=rows:sys.exit('Ordered patch list or digest does not match the reviewed manifest')
 # Work on an isolated subset first: validation failures never leave a partially patched full checkout.
 with tempfile.TemporaryDirectory(prefix='starling-roundtrip-') as td:
  mini=Path(td)
  for k in sorted(touched):
   if k in old:
    (mini/k).parent.mkdir(exist_ok=True,parents=True);shutil.copy2(src/k,mini/k)
  for p in patches:apply(mini,p)
  forward=tree(mini)[1]
  for p in reversed(patches):apply(mini,p,True)
  if tree(mini)[1]!={k:old[k] for k in touched if k in old}:sys.exit('Byte reversal mismatch')
 shutil.copytree(src,dst,symlinks=True,ignore=shutil.ignore_patterns('target','.git'))
 for p in patches:apply(dst,p)
 final,new=tree(dst)
 changed={k for k in old.keys()|new.keys() if old.get(k)!=new.get(k)}
 if changed!=touched:sys.exit('File-set mismatch: '+str(changed^touched))
 if forward!={k:new[k] for k in touched if k in new}:sys.exit('Byte replay mismatch')
 fork=src.with_name(src.name+'.fork')
 if fork.is_dir():dst.with_name(dst.name+'.fork').symlink_to(os.path.relpath(fork,dst.parent),target_is_directory=True)
 manifest=dict(source=initial,merged=final,base_files=len(old),merged_files=len(new),unchanged_files=len(set(old)-changed),
  touched_files=len(changed),patches=rows,reverse_and_reapply='byte-exact',files={k:{'before':old.get(k),'after':new.get(k)} for k in sorted(changed)})
 if len(sys.argv)>4 and want!=manifest:sys.exit('Mismatch with expected final source fingerprint')
 dst.with_name(dst.name+'.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n')
 print('SHA256',final,'|',len(old),'base,',len(new),'result,',len(changed),'delta,',manifest['unchanged_files'],'byte-identical | reverse/replay: OK')
if __name__=='__main__':main()
