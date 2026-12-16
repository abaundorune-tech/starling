#!/usr/bin/env python3
"""Replay one audited patch on the already integrated in-game Ink source."""
import sys,json,shutil,tempfile,os
from pathlib import Path
from tree import digest,tree,apply,run
root=Path(__file__).resolve().parent
BASE='1f8f3fbc4d40ee135c8c224ec916cd2e7a355f2c2cd85b412f266eb8239e190a'
allow={'crates/sunrise-client-gameplay/src/game/world/world_update.rs','crates/sunrise-client-render/src/gfx/section_upload.rs','crates/sunrise-client-render/src/streaming.rs'}
def assemble(src,patch,dst):
 if dst.exists() or dst.is_relative_to(src) or dst.with_suffix('.json').exists():raise RuntimeError('Choose an unused output path')
 input_sha,before=tree(src)
 assert input_sha==BASE,('wrong input',input_sha)
 files=run(src,'--numstat',str(patch)).strip().splitlines();affected={ln.split('\t')[-1] for ln in files}
 assert affected==allow,affected
 spec=json.loads(patch.with_suffix('.json').read_text())
 assert spec['manifest']==BASE and spec['sha256']==digest(patch)
 assert spec['source_before']=={p:before[p] for p in allow}
 with tempfile.TemporaryDirectory(prefix='starling-upload-proof-') as name:
  mini=Path(name)
  for p in allow:
   (mini/p).parent.mkdir(exist_ok=True,parents=True);shutil.copy2(src/p,mini/p)
  apply(mini,patch)
  assert tree(mini)[1]==spec['source_after']
  apply(mini,patch,True)
  assert tree(mini)[1]==spec['source_before']
 shutil.copytree(src,dst,symlinks=True,ignore=shutil.ignore_patterns('target','.git'))
 apply(dst,patch)
 sha,after=tree(dst)
 sibling=src.with_name(src.name+'.fork')
 if sibling.is_dir():dst.with_name(dst.name+'.fork').symlink_to(os.path.relpath(sibling,dst.parent),target_is_directory=True)
 assert {p for p in before.keys()|after.keys() if before.get(p)!=after.get(p)}==allow
 assert {p:after[p] for p in allow}==spec['source_after']
 m={**spec,'merged':sha,'files':len(after),'unchanged':len(after)-len(allow)}
 if len(sys.argv)>4:assert json.loads(Path(sys.argv[4]).read_text())==m,'unexpected result digest'
 dst.with_suffix('.json').write_text(json.dumps(m,indent=2)+'\n')
 print('SHA256',sha,'| source',input_sha,'| 3 files changed,',m['unchanged'],'identical, reverse/replay OK',flush=True)
if __name__=='__main__':assemble(*[Path(t).resolve() for t in sys.argv[1:4]])
