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
print('Isolated diagnostic package: private storage, no backup, online sign-in disabled by build flag')
