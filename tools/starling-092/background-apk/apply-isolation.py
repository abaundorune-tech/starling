#!/usr/bin/env python3
"""Prepare a private, offline-account-only diagnostic package, not Preview."""
from pathlib import Path
import sys
root = Path(sys.argv[1])
build = root / 'packaging/android/build_apk.py'
s = build.read_text()
assert s.count('DEV_SUFFIX = ".dev"') == 1
assert s.count('"dev": (DEV_SUFFIX, " Dev")') == 1
s = s.replace('DEV_SUFFIX = ".dev"', 'DEV_SUFFIX = ".backgroundtest"')
s = s.replace('"dev": (DEV_SUFFIX, " Dev")', '"dev": (DEV_SUFFIX, " Background TEST")')
build.write_text(s)
manifest = root / 'packaging/android/AndroidManifest.xml'
s = manifest.read_text()
for line in [
    '    <uses-permission android:name="android.permission.MANAGE_EXTERNAL_STORAGE" />\n',
    '    <uses-permission android:name="android.permission.WRITE_EXTERNAL_STORAGE" android:maxSdkVersion="29" />\n',
    '    <uses-permission android:name="android.permission.READ_EXTERNAL_STORAGE" android:maxSdkVersion="32" />\n',
    '    <uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES" />\n',
]:
    assert s.count(line) == 1
    s = s.replace(line, '')
assert s.count('    <application\n') == 1
s = s.replace('    <application\n', '    <application android:allowBackup="false"\n')
manifest.write_text(s)
activity = root / 'packaging/android/java/io/github/juanluci/starling/StarlingActivity.java'
s = activity.read_text()
def replace_method(source, signature, body):
    assert source.count(signature) == 1
    start = source.index(signature) + len(signature)
    depth = 1
    for i in range(start, len(source)):
        if source[i] == '{': depth += 1
        if source[i] == '}':
            depth -= 1
            if depth == 0:
                return source[:start] + '\n' + body + '\n    ' + source[i:]
    raise ValueError(signature)
s = replace_method(s, 'static String sharedFolder(Context context) {',
                   '        return null; // Diagnostic never adopts a shared player folder.')
s = replace_method(s, 'public boolean sunriseAndroidInstalled() {', '        return false;')
s = replace_method(s, 'public boolean importFromSunriseAndroid() {', '        return false;')
activity.write_text(s)
accounts = root / 'crates/sunrise-client/src/accounts.rs'
s = accounts.read_text()
block = '''
    if option_env!("STARLING_BACKGROUND_TEST_NO_ACCOUNTS") == Some("1") {
        let (generation, _) = begin(State::Starting);
        finish(generation, Err("Online sign-in is disabled in this test build".into()));
        return;
    }
'''
for sig in ['pub fn sign_in_ely(username: String, password: String, otp: String) {', 'pub fn sign_in() {']:
    assert s.count(sig) == 1
    s = s.replace(sig, sig + block)
accounts.write_text(s)
# The existing resource-pack import is capped at 256 MiB; prepared Minecraft
# assets may exceed that. Raise the cap only for the explicitly selected Preview
# resource-export document, not for arbitrary packs or user-selected files.
content = root / 'crates/sunrise-client/src/ha_launcher/content_files.rs'
s = content.read_text()
start = s.index('pub fn copy_bounded(')
end = s.index('\n#[cfg(test)]', start)
original = s[start:end]
assert original.count('MAX_INPUT') == 1 and original.count('256 MiB') == 1
large = (original.replace('pub fn copy_bounded(', 'pub fn copy_preview_resources_bounded(')
         .replace('MAX_INPUT', '(4u64 << 30)').replace('256 MiB', '4 GiB'))
content.write_text(s[:end] + '\n' + large + s[end:])
documents = root / 'crates/sunrise-client/src/ha_launcher/documents.rs'
s = documents.read_text()
assert s.count('    cache: PathBuf,\n}') == 1
s = s.replace('    cache: PathBuf,\n}', '    cache: PathBuf,\n    preview_resources: bool,\n}', 1)
assert s.count('        cache,\n    });') == 3
s = s.replace('        cache,\n    });', '        cache,\n        preview_resources: false,\n    });')
assert s.count('    let Some(pending) = pending else {') == 1
s = s.replace('    let Some(pending) = pending else {', '    let Some(mut pending) = pending else {')
anchor = '    STATE.lock().unwrap_or_else(|e| e.into_inner()).working = true;'
assert s.count(anchor) == 1
s = s.replace(anchor, '''    // Only the specific read-only document exposed by the Preview app is
    // eligible for the larger prepared-resources import limit.
    pending.preview_resources = uri.starts_with("content://io.github.juanluci.starling.preview.documents/")
        && uri.ends_with("/document/prepared-resources-export");
''' + anchor)
old = '''        content_files::copy_bounded(&mut input, &mut output, |bytes| {
            notice(
                format!("Importing {}: {} KiB", request.kind.label(), bytes / 1024),
                false,
            );
            !CANCEL.load(Ordering::Relaxed)
        })?;'''
new = '''        let progress = |bytes| {
            notice(
                format!("Importing {}: {} KiB", request.kind.label(), bytes / 1024),
                false,
            );
            !CANCEL.load(Ordering::Relaxed)
        };
        if request.preview_resources && request.kind == Kind::Packs && name == "prepared-resources.zip" {
            content_files::copy_preview_resources_bounded(&mut input, &mut output, progress)?;
        } else {
            content_files::copy_bounded(&mut input, &mut output, progress)?;
        }'''
assert s.count(old) == 1
s = s.replace(old, new)
documents.write_text(s)
print('Isolated diagnostic package: private storage, no backup, online sign-in disabled by build flag')
