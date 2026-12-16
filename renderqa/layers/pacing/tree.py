#!/usr/bin/env python3
"""Replay reviewed Starling in-game Ink overlays without ever writing to the original source."""
from hashlib import file_digest,sha256
from pathlib import Path
import tempfile,sys,subprocess,shutil,json,os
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
