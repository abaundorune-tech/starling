#!/usr/bin/env python3
"""Regression tests for package and trust guards using recorded Preview41 reports, no signed candidate."""
import argparse
from pathlib import Path
import tempfile
import zipfile
import verify_upgrade as v
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('preview41_ci_zip',type=Path);a=p.parse_args()
    with zipfile.ZipFile(a.preview41_ci_zip) as z:
        b,c,m=[z.read(k).decode() for k in ('badging.txt','certificates.txt','manifest.txt')]
    v.identity(b,c,m,41)
    b=b.replace("versionCode='41'","versionCode='42'"); m=m.replace('versionCode(0x0101021b)=41','versionCode(0x0101021b)=42')
    v.identity(b,c,m,42)
    mutants=[
        ('side-by-side package',b.replace(v.PKG,'io.github.juanluci.starling.r6.dev'),c,m),
        ('not a version increase',b.replace("versionCode='42'","versionCode='41'"),c,m),
        ('disallowed ABI',b.replace("native-code: 'arm64-v8a'","native-code: 'x86_64'"),c,m),
        ('debuggable',b+'\napplication-debuggable\n',c,m),
        ('different signer',b,c.replace(v.CERT,'0'*64),m),
        ('additional signer',b,c.replace('signers: 1','signers: 2'),m),
        ('v3 verification missing',b,c.replace('Verified using v3 scheme','Unused v3 scheme'),m),
        ('permission drift',b,c,m.replace('android.permission.INTERNET','android.permission.CAMERA')),
    ]
    for label,bad,crt,manifest in mutants:
        try:v.identity(bad,crt,manifest,42)
        except v.CheckError:continue
        raise AssertionError('accepted '+label)
    with tempfile.TemporaryDirectory() as td:
        root=Path(td); sub=root/'gate';sub.mkdir(); file=sub/'wire.rs';file.write_text('admitted()'); baseline=v.group(root,'gate',42)
        file.write_text('other()'); assert v.group(root,'gate',42)!=baseline
        file.write_text('admitted()'); extra=sub/'new.rs';extra.touch(); assert v.group(root,'gate',42)!=baseline
    print(f'PASS: baseline + version-only positive controls, {len(mutants)} Android identity/manifest negative mutations, protocol directory modification and addition guards.')
if __name__=='__main__':main()
