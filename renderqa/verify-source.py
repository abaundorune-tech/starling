#!/usr/bin/env python3
"""Check an exact Starling packaging-only overlay and the resulting Android source policy."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

BASE = '08eb4b727e0042c34d025243707dd4a234ba5e4a1bbd2ac2626513b503765e88'
PKG = 'io.github.juanluci.starling'
QA = PKG + '.renderqa'
ANDROID = '{http://schemas.android.com/apk/res/android}'
BUILD = Path('packaging/android/build_apk.py')
JAVA = Path('packaging/android/java/io/github/juanluci/starling')
CHANGED = {BUILD.as_posix(), (JAVA/'StarlingActivity.java').as_posix(), (JAVA/'UpdateProvider.java').as_posix()}

def content_digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()

def fingerprint(root):
    h = hashlib.sha256()
    values = {}
    for p in sorted(root.rglob('*'), key=lambda p: p.relative_to(root).as_posix()):
        r = p.relative_to(root)
        if '.git' in r.parts or 'target' in r.parts:
            continue
        if p.is_symlink(): kind, val = 'link', os.readlink(p)
        elif p.is_file(): kind, val = 'file', content_digest(p)
        else: continue
        key = r.as_posix()
        h.update((json.dumps([key, kind, val], ensure_ascii=True, separators=(',',':')) + '\n').encode())
        values[key] = (kind,val)
    return h.hexdigest(), values

def mod(path, name):
    s = importlib.util.spec_from_file_location(name, path)
    sys.dont_write_bytecode = True
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m

def attributes(node, *attrs):
    return [node.get(ANDROID + a) for a in attrs]

def choose(app, tag, role):
    return next(e for e in app.findall(tag) if e.get(ANDROID + 'name') == PKG + '.' + role)

def checks(src, dst, out):
    original = mod(src/BUILD, 'original_packaging')
    builder = mod(dst/BUILD, 'qa_packaging')
    raw = (src/BUILD.parent/'AndroidManifest.xml').read_text()
    assert builder.VERSION_CODE == 30 and builder.ABI == 'arm64-v8a'
    for mode in None, 'dev', 'preview':
        s,l = original.VARIANTS[mode] if mode else ('','')
        expected = raw.replace('@APPLICATION_ID@', PKG+s).replace('@LABEL@', 'Starling'+l)
        assert builder.rendered_manifest(raw, mode) == (expected, PKG+s)
    manifest, target = builder.rendered_manifest(raw, 'renderqa')
    root = ET.fromstring(manifest)
    a = root.find('application')
    assert target == QA and root.get('package') == QA and root.get(ANDROID+'sharedUserId') is None
    assert attributes(a,'label','allowBackup','requestLegacyExternalStorage') == ['Starling Render QA','false',None]
    assert root.find('queries') is None
    observed_permissions = {p.get(ANDROID+'name') for p in root.findall('uses-permission')}
    expected_off = {
        'android.permission.MANAGE_EXTERNAL_STORAGE', 'android.permission.WRITE_EXTERNAL_STORAGE',
        'android.permission.READ_EXTERNAL_STORAGE', 'android.permission.REQUEST_INSTALL_PACKAGES',
    }
    assert not observed_permissions & expected_off
    assert observed_permissions == {p.get(ANDROID+'name') for p in ET.fromstring(raw).findall('uses-permission')} - expected_off
    assert [attributes(e,'glEsVersion','required') for e in root.findall('uses-feature') if e.get(ANDROID+'glEsVersion')] == [['0x00030000','true']]
    assert attributes(choose(a,'activity','LauncherActivity'),'exported','taskAffinity','process') == ['false',QA+'.launcher',':launcher']
    launcher = choose(a,'activity-alias','StarlingActivity')
    assert attributes(launcher,'targetActivity','exported') == [PKG+'.LauncherActivity','true']
    assert attributes(launcher.find('intent-filter/action'),'name') == ['android.intent.action.MAIN']
    assert attributes(launcher.find('intent-filter/category'),'name') == ['android.intent.category.LAUNCHER']
    assert not a.findall('activity/intent-filter')
    activity = choose(a,'activity','GameActivity')
    assert {tuple(attributes(e,'name','value')) for e in activity.findall('meta-data')} >= {
        ('android.app.lib_name','sunrise_android'), ('android.app.func_name','starling_on_create'),
    }
    assert len(a.findall('provider')) == 2
    assert attributes(choose(a,'provider','GameFolderProvider'),'authorities','exported','grantUriPermissions','permission') == [QA+'.documents','true','true','android.permission.MANAGE_DOCUMENTS']
    assert attributes(choose(a,'provider','UpdateProvider'),'authorities','exported','grantUriPermissions') == [QA+'.updates','false','true']
    shortcuts = (dst/BUILD.parent/'res/xml/shortcuts.xml').read_text().replace('@APPLICATION_ID@',target)
    assert attributes(ET.fromstring(shortcuts).find('shortcut/intent'),'targetPackage','targetClass') == [QA,PKG+'.DiagnosticsActivity']
    (out/'AndroidManifest.RenderQA.xml').write_text(manifest+'\n')
    (out/'shortcuts.RenderQA.xml').write_text(shortcuts)
    # Native callbacks and provider scope: source remains unchanged.
    native = (dst/'crates/sunrise-client/src/android_lib.rs').read_text()
    assert re.search(r'fn Java_io_github_juanluci_starling_StarlingActivity_onStorage\([^}]+if folder\.is_null\(\)\s*\{\s*return;',native)
    rust = (dst/'crates/sunrise-client/src/android.rs').read_text()
    assert re.search(r'fn game_folder\([^}]+SHARED_FOLDER\.get\(\) else \{\s*return private\.to_path_buf',rust)
    provider = (dst/JAVA/'GameFolderProvider.java').read_text()
    assert 'GameFolder.choose(context.getFilesDir(), StarlingActivity.sharedFolder(context))' in provider
    assert 'getContext().getPackageName() + ".documents"' in provider
    activity_source = (dst/JAVA/'StarlingActivity.java').read_text()
    assert 'onStorage(sharedFolder(this));' in activity_source
    assert re.search(r'public boolean installUpdate\(String name\) \{\s*if \(renderQa\(this\)\) return false;',activity_source)
    assert re.search(r'public void openFileAccessSettings\(\) \{\s*if \(renderQa\(this\)\) return;',activity_source)
    assert 'return !renderQa(this) && SunriseImport.installed(this);' in activity_source
    cli = [sys.executable,'-B',str(dst/BUILD),'--renderqa']
    clean = {k:v for k,v in os.environ.items() if k not in builder.SIGNING_ENV}
    for cmd in [['--dev'],['--preview'],['--online'],['--abi','x86_64'],['--install'],['--no-build']]:
        done = subprocess.run(cli+cmd, capture_output=True, text=True, env=clean)
        assert done.returncode == 2 and 'fresh ARM64' in done.stderr, cmd
    for name in builder.SIGNING_ENV:
        done = subprocess.run(cli, capture_output=True, text=True, env=dict(clean,**{name:'fixture-not-a-secret'}))
        assert done.returncode == 2 and 'refuses release/Preview signing' in done.stderr, name
    help_result = subprocess.check_output(cli + ['--help'], text=True, env=clean)
    assert 'Starling Render QA' in help_result and QA in help_result
    print('Manifest and source/JNI/provider policy: PASS; existing release/Dev/Preview rendering byte-identical')
    print('Six contradictory CLI combinations and four signing variables rejected before touching SDK/build')

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('frozen_base',type=Path)
    parser.add_argument('patch',type=Path)
    parser.add_argument('output',type=Path,help='new output; includes detached candidate and evidence')
    parser.add_argument('--expect',help='expected detached target fingerprint')
    args=parser.parse_args()
    base,patch,out=(p.resolve() for p in (args.frozen_base,args.patch,args.output))
    assert not out.exists() and not out.is_relative_to(base)
    before, initial = fingerprint(base)
    if before != BASE:
        sys.exit(f'Unknown source fingerprint {before}; expected {BASE}')
    out.mkdir(parents=True)
    tree = out/'game'
    command = lambda wd,*extra: subprocess.run(['git','-C',str(wd),'apply',*extra,
        '--whitespace=error-all',str(patch)],check=True)
    command(base,'--check')
    with tempfile.TemporaryDirectory(prefix='starling-renderqa-roundtrip-') as name:
        work = Path(name)
        for f in CHANGED:
            (work/f).parent.mkdir(exist_ok=True,parents=True)
            shutil.copy2(base/f,work/f)
        command(work)
        _, forward = fingerprint(work)
        assert set(forward) == CHANGED
        command(work,'--reverse','--check')
        command(work,'--reverse')
        assert fingerprint(work)[1] == {k:initial[k] for k in CHANGED}
    shutil.copytree(base,tree,symlinks=True,ignore=shutil.ignore_patterns('target','.git'))
    command(tree)
    after, final = fingerprint(tree)
    changed = {k for k in initial.keys()|final.keys() if initial.get(k)!=final.get(k)}
    assert changed==CHANGED and forward=={k:final[k] for k in CHANGED}
    if args.expect:
        assert after==args.expect,(after,args.expect)
    checks(base,tree,out)
    assert fingerprint(tree)==(after,final) and fingerprint(base)==(before,initial)
    manifest = dict(base=before, new=after, changed=len(changed), unchanged=len(initial)-len(changed),
                    patch=content_digest(patch), reverse_replay='byte-exact',
                    contents={k:[initial[k][1],final[k][1]] for k in sorted(changed)})
    (out/'fingerprints.json').write_text(json.dumps(manifest,indent=2)+'\n')
    print(json.dumps(manifest,indent=2))

if __name__ == '__main__': main()
