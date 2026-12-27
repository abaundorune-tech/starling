#!/usr/bin/env python3
"""Source guard for exact Starling Preview41 -> optional MD3 update, plus signed APK checks.
Reads no private key, Android user data, remote services or device. Python standard library.
See QA.md for Android-only acceptance and export commands.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import zipfile

PKG = 'io.github.juanluci.starling.preview'
CERT = '6355c0a028ce176db4749e36b7bf70186aaefc93106039ce842a823ebafd834a'
MANIFEST = 'a16b73faf9ede787e19970ac20126efab21b2cb1fe0d830d49ba84abee2cde1a'
FORK = '42b679736c1b73468c1a4b816e1286f566c2803a'
HOME = Path(__file__).resolve().parent
# Whole protocol/remote and account storage/auth kept separate from UI code, not just UI selector.
PROTECTED = [
    'Cargo.lock', 'Cargo.toml', 'crates/sunrise-protocol', 'crates/sunrise-sim/src/raw_payloads',
    'crates/sunrise-client-gameplay/src/game/network', 'crates/sunrise-client/src/net',
    'crates/sunrise-client/src/net.rs', 'crates/sunrise-client/src/multiplayer.rs',
    'crates/sunrise-client/src/accounts.rs', 'crates/sunrise-client/src/multiaccount_authorize.rs',
    *['crates/sunrise-client/src/ha_launcher/'+s+'.rs' for s in (
        'catalog', 'login', 'launch_route', 'document_store', 'display', 'proxy', 'port_net')],
    'packaging/android/AndroidManifest.xml', 'packaging/android/java',
    'packaging/android/build_apk.py',
]

class CheckError(ValueError): pass

def check(value, message):
    if not value:
        raise CheckError(message)

def digest(data): return hashlib.sha256(data).hexdigest()

def group(tree, path, code):
    """Length-delimited per-file hashes and names. Missing/added/renamed files matter."""
    root = tree / path
    check(root.exists() and not root.is_symlink(), 'Missing or symlink: '+path)
    files = sorted(x for x in root.rglob('*') if x.is_file() or x.is_symlink()) if root.is_dir() else [root]
    check(files, 'Empty protected path: '+path)
    entries = []
    for f in files:
        check(not f.is_symlink(), 'Unexpected symlink: '+str(f))
        data = f.read_bytes()
        # This screen intentionally changes its row geometry, painting and read-only label
        # lookup. Seal the transport-changing dispatch, not the paint calls in the same file.
        if path == 'crates/sunrise-client/src/multiplayer.rs':
            reviewed = {41:'997ababdf99d139381c0a9752419ead0d8399fbdce13059ed62ad4681f3399a3',
                        42:'b7578bfd83285ffd5e8c94b03bf3425ed3bbe4f61b72001c8c2f0c910483d920'}
            check(digest(data)==reviewed.get(code), 'Unexpected full multiplayer.rs postimage; review its UI/transport diff before updating the pin')
            pattern=rb'(?ms)^            if let Self::JavaVersion \{ list, page \} = self \{.*?^                return Outcome::None;\n            \}'
            found=re.findall(pattern,data)
            check(len(found)==1 and data.count(b'::set_java_version(')==1 and b'::set_java_version(' in found[0],
                  'Java version selector no longer constrained to the protected event path')
            data=found[0]
        if path == 'packaging/android/build_apk.py':
            data, n = re.subn(rb'(?m)^VERSION_CODE = '+str(code).encode()+rb'$',
                              b'VERSION_CODE = 41', data)
            check(n == 1, f'Expected exactly one VERSION_CODE = {code} in build_apk.py')
        entries.append([str(f.relative_to(tree)), digest(data)])
    return [len(files), digest(json.dumps(entries,separators=(',',':'),ensure_ascii=True).encode())]

def source(tree, code, golden):
    expected=json.loads(golden.read_text())
    check(expected.get('fork') == FORK and set(expected['protected']) == set(PROTECTED), 'Wrong baseline guard')
    bad = [p for p in PROTECTED if group(tree,p,code) != expected['protected'][p]]
    check(not bad, 'Protected source changed: '+', '.join(bad))
    print(f'PASS: {len(PROTECTED)} protected paths, {sum(v[0] for v in expected["protected"].values())} files; Android package build script differs at most in versionCode.')

def apk_zip(path):
    with zipfile.ZipFile(path) as z:
        names=z.namelist()
        check(len(names)==len(set(names)), 'Duplicate APK ZIP entry')
        check(z.testzip() is None, 'APK CRC failure')
        check({'assets/notices/LICENSE', 'assets/notices/SOURCE.txt','lib/arm64-v8a/libsunrise_android.so'} <= set(names), 'Missing ARM64 runtime or legal notices')
        check({p.split('/')[1] for p in names if p.startswith('lib/') and p.endswith('.so')} == {'arm64-v8a'}, 'Wrong ABI set')

def identity(badging,certs,manifest,code):
    lines = badging.splitlines()
    correct = f"package: name='{PKG}' versionCode='{code}' versionName='0.9.2-preview'"
    check(len(re.findall(r'^package: ',badging,re.M))==1 and (lines[0] == correct or lines[0].startswith(correct+' ')), 'Package/version mismatch')
    check("native-code: 'arm64-v8a'" in lines and 'application-debuggable' not in lines, 'Not a release-mode, ARM64-only APK')
    certlines = certs.splitlines()
    check('Number of signers: 1' in certlines and f'Signer #1 certificate SHA-256 digest: {CERT}' in certlines, 'Wrong Preview signing identity')
    for sig in ('v2','v3'):
        check(re.search(rf'^Verified using {sig} scheme.*: true$',certs,re.M), 'Missing verified '+sig)
    # Version code is the **only** allowed difference in the compiled manifest.
    normalized = re.sub(r' \(line=[0-9]+\)', '', manifest)
    normalized, count=re.subn(r'(versionCode\(0x[0-9a-f]+\)=)'+str(code)+r'$',r'\g<1>32',normalized,flags=re.M)
    check(count == 1 and digest(normalized.encode()) == MANIFEST, 'Compiled manifest changed beyond versionCode')

def run(argv): return subprocess.run(argv,check=True,stdout=subprocess.PIPE,text=True).stdout

def apk(path, code, sdk):
    apk_zip(path)
    run([sdk/'zipalign','-c','-P','16','4',path])
    identity(run([sdk/'aapt2','dump','badging',path]),run([sdk/'apksigner','verify','--verbose','--print-certs',path]),
             run([sdk/'aapt2','dump','xmltree','--file','AndroidManifest.xml',path]),code)

def main():
    p=argparse.ArgumentParser(description=__doc__); modes=p.add_subparsers(dest='mode',required=True)
    q=modes.add_parser('source'); q.add_argument('tree',type=Path); q.add_argument('--code',type=int,default=42)
    q=modes.add_parser('apk'); q.add_argument('old',type=Path); q.add_argument('new',type=Path); q.add_argument('--code',type=int,default=42)
    q.add_argument('--build-tools',type=Path,default=Path(os.environ.get('ANDROID_HOME','/nonexistent'))/'build-tools/35.0.0')
    a=p.parse_args()
    if a.mode=='source': source(a.tree.resolve(),a.code,HOME/'preview41_protected.json')
    else:
        check(a.code>41, 'Candidate must have higher versionCode')
        apk(a.old,41,a.build_tools); apk(a.new,a.code,a.build_tools)
        print(f'PASS: CRC, identifiers, signer v2/v3, alignment, mask-normalized full manifest, notices, ABI: Preview41 -> Preview{a.code}. Not an Android install or theme test.')
if __name__=='__main__':
    try: main()
    except (CheckError,KeyError,zipfile.BadZipFile,OSError,subprocess.CalledProcessError) as e:
        print('FAIL:',e,file=sys.stderr); sys.exit(1)
