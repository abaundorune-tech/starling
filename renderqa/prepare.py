#!/usr/bin/env python3
"""Replay pinned public-source overlays, then isolate Android Render QA packaging."""
import argparse
from hashlib import file_digest
from pathlib import Path

import subprocess
import sys
import tempfile

ROOT = Path(__file__).parent.resolve()
FORK = '6d5f2ef06e4b9fde217b7d1958b08f3e58311d85d6dbc7f94a7ee0dd4b664ac4'
UPSTREAM = 'def7ed6a2f95caf8ec78eea2ec715879061590bbe910853f2c00f459cb1e1002'
PATCH = '059871b0350ad041d451aa179b94290030358743bad5e5a8aa8bb41f6425a233'
TARGET = '9327e91a7fcbcdb061c9304fc71e251025db80e7213987235fccc1f2d0119b1c'

def run(*args, **kw):
    subprocess.run([str(x) for x in args],check=True,**kw)

def verify(file,wanted):
    with file.open('rb') as f:
        actual=file_digest(f,'sha256').hexdigest()
    if wanted != actual:
        sys.exit(f'{file.name}: incorrect SHA-256 {actual}')
    print(f'{file.name}: SHA-256 verified',flush=True)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('fork_archive',type=Path)
    parser.add_argument('upstream_archive',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('--android-jar',type=Path,help='also run SDK 36 Java and actual storage policy tests')
    args=parser.parse_args()
    fork,upstream,out=(p.resolve() for p in (args.fork_archive,args.upstream_archive,args.output))
    patch=ROOT/'Starling-RenderQA-packaging.patch'
    layers=ROOT/'layers'
    if out.exists(): parser.error('output must be a new directory')
    verify(fork,FORK);verify(upstream,UPSTREAM);verify(patch,PATCH)
    run('sha256sum','-c',ROOT/'layers.sha256',cwd=layers)
    with tempfile.TemporaryDirectory(prefix='starling-qasource-',dir=out.parent) as tmp:
        tmp=Path(tmp)
        stage,ink,pacing,relink=(layers/x for x in ('studio','ink','pacing','relink'))
        p=lambda *a: run(sys.executable,'-B',*a)
        run('bash',stage/'assemble.sh',fork,upstream,tmp/'studio')
        p(ink/'scripts/merge.py',tmp/'studio',ink/'patches',tmp/'ink',ink/'merged.json')
        p(pacing/'assemble.py',tmp/'ink',pacing/'Starling-Upload.patch',tmp/'pacing',pacing/'paced-expected.json')
        p(relink/'assemble.py',tmp/'pacing',relink/'patches',tmp/'relink',relink/'game-expected.json')
        p(ROOT/'verify-source.py',tmp/'relink',patch,out,'--expect',TARGET)
        if args.android_jar:
            p(ROOT/'verify-java.py',tmp/'relink',out/'game',args.android_jar,tmp/'java',
              '--compiler-shim',ROOT/'Compile.java')
    print(f'Render QA source ready: {out/"game"}')

if __name__ == '__main__': main()
