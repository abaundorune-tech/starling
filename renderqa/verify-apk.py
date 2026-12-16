#!/usr/bin/env python3
"""Fail closed unless a linked Render QA APK has the intended identity, archive and trust properties."""
import argparse
import hashlib
from pathlib import Path
import re
import struct
import subprocess
import zipfile

PKG = 'io.github.juanluci.starling'
QA = PKG + '.renderqa'

def output(*args):
    return subprocess.check_output([str(x) for x in args],text=True,stderr=subprocess.STDOUT)


def verify_launcher(xml):
    # AAPT2 badging omits aliases to an unexported activity. Android
    # resolves the exported MAIN/LAUNCHER alias from the compiled manifest.
    nodes, stack = [], []
    for line in xml.splitlines():
        element = re.match(r'^(\s*)E: ([\w-]+)(?=\s|$)', line)
        if element:
            indent, tag = len(element[1]), element[2]
            while stack and stack[-1][0] >= indent:
                stack.pop()
            node = (indent, tag, {}, [])
            (stack[-1][3] if stack else nodes).append(node)
            stack.append(node)
            continue
        attr = re.match(r'^\s*A: (?:\S+:)?([\w-]+)(?:\([^)]*\))?\s*=\s*(.*)$', line)
        if attr and stack:
            raw = attr[2]
            value = re.match(r'^"([^"]*)"', raw)
            stack[-1][2][attr[1]] = value[1] if value else raw

    def unique(children, tag, name=None):
        matching = [n for n in children if n[1] == tag and
                    (name is None or n[2].get('name') == name)]
        assert len(matching) == 1, (tag, name, len(matching))
        return matching[0]

    root = unique(nodes, 'manifest')
    assert root[2].get('package') == QA and 'sharedUserId' not in root[2]
    app = unique(root[3], 'application')
    target = unique(app[3], 'activity', PKG + '.LauncherActivity')
    assert target[2].get('exported') in ('false', '(type 0x12)0x0')
    assert target[2].get('taskAffinity') == QA + '.launcher'
    assert not any(n[1] == 'intent-filter' for n in target[3])
    alias = unique(app[3], 'activity-alias', PKG + '.StarlingActivity')
    assert alias[2].get('exported') in ('true', '(type 0x12)0xffffffff')
    assert alias[2].get('targetActivity') == PKG + '.LauncherActivity'
    intent = unique(alias[3], 'intent-filter')
    unique(intent[3], 'action', 'android.intent.action.MAIN')
    unique(intent[3], 'category', 'android.intent.category.LAUNCHER')
    assert [n[1] for n in intent[3]] == ['action', 'category']

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('apk',type=Path)
    parser.add_argument('build_tools',type=Path)
    parser.add_argument('new_report_dir',type=Path)
    args = parser.parse_args()
    apk,tools,report = (p.resolve() for p in (args.apk,args.build_tools,args.new_report_dir))
    if report.exists(): parser.error('new report directory required')
    assert apk.name == 'starling-renderqa-0.9.2-arm64-v8a.apk'
    signing = output(tools/'apksigner','verify','--verbose','--print-certs',apk)
    assert 'Verifies' in signing and 'Number of signers: 1' in signing, signing
    for version in (2, 3):
        prefix = f'Verified using v{version} scheme'
        assert any(line.startswith(prefix) and line.rsplit(':', 1)[-1].strip() == 'true'
                   for line in signing.splitlines()), signing
    # Name alone does not prove a separate key; provenance is the virgin target/android-renderqa
    # and the packaging CLI's rejection of any signing override.
    assert re.search(r'^Signer #1 certificate DN: CN=Horizon Android debug$',signing,re.M), signing
    # The SDK's exit code is the verdict; output can vary by version.
    output(tools/'zipalign','-c','-P','16','-v','4',apk)
    badging = output(tools/'aapt2','dump','badging',apk)
    assert f"package: name='{QA}' versionCode='30' versionName='0.9.2-renderqa'" in badging, badging
    assert "application-label:'Starling Render QA'" in badging, badging
    assert "native-code: 'arm64-v8a'" in badging
    xml = output(tools/'aapt2','dump','xmltree','--file','AndroidManifest.xml',apk)
    verify_launcher(xml)
    false_backup = r'(?mi)\ballowBackup(?:\([^)]*\))?\s*=\s*(?:"?false"?|\(type\s+0x12\)\s*0x0+)(?:\s|$)'
    assert re.search(false_backup,xml), 'AAPT2 output does not prove backup isolation'
    deny = (
        'android.permission.MANAGE_EXTERNAL_STORAGE','android.permission.READ_EXTERNAL_STORAGE',
        'android.permission.WRITE_EXTERNAL_STORAGE','android.permission.REQUEST_INSTALL_PACKAGES',
        'android.intent.action.VIEW','android.intent.action.SEND', 'requestLegacyExternalStorage',
        'dev.sunrise.android', PKG+'.documents',PKG+'.updates',
    )
    assert all(p not in xml for p in deny), [p for p in deny if p in xml]
    assert all(p in xml for p in (QA+'.documents',QA+'.updates',QA+'.launcher','MANAGE_DOCUMENTS'))
    authorities=[a for a in xml.splitlines() if re.search(r':authorities(?:\([^)]*\))?\s*=',a)]
    assert len(authorities)==2 and all(QA+'.' in line for line in authorities)
    with zipfile.ZipFile(apk) as z:
        names=z.namelist()
        assert z.testzip() is None and len(set(names))==len(names)
        assert {'AndroidManifest.xml','classes.dex','lib/arm64-v8a/libsunrise_android.so'} <= set(names)
        native = [n for n in names if n.startswith('lib/') and n.endswith('.so')]
        assert native and all(n.startswith('lib/arm64-v8a/') for n in native)
        assert all(not n.endswith(('.jks','.keystore','.p12')) for n in names)
        assert all(not n.startswith(('saves/','profiles/','accounts/')) for n in names)
        for n in native:
            info=z.getinfo(n)
            if info.compress_type==zipfile.ZIP_STORED:
                with apk.open('rb') as raw:
                    raw.seek(info.header_offset)
                    header=raw.read(30)
                    assert header[:4]==b'PK\x03\x04', n
                    name_len,extra_len=struct.unpack_from('<HH',header,26)
                    assert (info.header_offset+30+name_len+extra_len)%16384==0, n
            with z.open(n) as f:
                e=f.read(64)
                assert e[:6]==b'\x7fELF\x02\x01' and struct.unpack_from('<H',e,18)[0]==183, n
                off=struct.unpack_from('<Q',e,32)[0]
                entsize,entries=struct.unpack_from('<HH',e,54)
                f.seek(off)
                segments=0
                for _ in range(entries):
                    h=f.read(entsize)
                    if struct.unpack_from('<I',h)[0]==1:
                        segments+=1
                        assert struct.unpack_from('<Q',h,48)[0]>=16384, n
                assert segments>0,n
    with apk.open('rb') as f:
        sha=hashlib.file_digest(f,'sha256').hexdigest()
    report.mkdir()
    for name,value in [('sha256.txt',f'{sha}  {apk.name}\n'),('badging.txt',badging),
                       ('manifest-compiled.txt',xml),('certificates.txt',signing)]:
        (report/name).write_text(value)
    print(f'{apk.name}: {apk.stat().st_size} bytes, SHA-256 {sha}')
    print('CRC, 16 KiB alignment, ARM64 ELF headers, signature, identity and compiled isolation: PASS')

if __name__ == '__main__':
    try:
        main()
    except subprocess.CalledProcessError as e:
        raise SystemExit(f'SDK verification failed (exit {e.returncode}): {e.output}') from e
