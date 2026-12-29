#!/usr/bin/env python3
"""Apply Preview45 presentation-only version-picker improvements and test their layout.
No changes to protocol, network, login, storage, or signing implementation.
"""
import json
import pathlib
import re
import subprocess
import sys
import tempfile

root = pathlib.Path(sys.argv[1])
rustc = sys.argv[2]
source = root / "crates/sunrise-client/src/multiplayer.rs"
text = source.read_text(encoding="utf-8")
def once(value, old, new):
    if value.count(old) != 1:
        raise RuntimeError("expected exactly one anchor: " + old[:100])
    return value.replace(old, new, 1)

anchor = '#[cfg(feature = "protocol-778-dev")]\nfn java_label('
helper = '''#[cfg(feature = "protocol-778-dev")]
fn java_initial_page(height: f32, versions: &[(i32, &str)], selected: i32) -> usize {
    let (_, rows, _) = java_page(height, 0, versions.len());
    versions.iter().position(|&(id, _)| id == selected).map_or(0, |index| index / rows)
}
'''
text = once(text, anchor, helper + anchor)
text = once(text, '''if matches!(self, Self::List { .. }) && id == Some(JAVA_VERSION_BUTTON) {
                return Outcome::Open(Box::new(Self::JavaVersion {
                    list: Box::new(self.clone()),
                    page: 0,
                }));
            }''', '''if matches!(self, Self::List { .. }) && id == Some(JAVA_VERSION_BUTTON) {
                let page = java_initial_page(
                    h, crate::net::java_versions(), crate::net::selected_java_version()
                );
                return Outcome::Open(Box::new(Self::JavaVersion {
                    list: Box::new(self.clone()),
                    page,
                }));
            }''')
text = once(text, '''let cancel = crate::lang::get_or("gui.cancel", "Cancel");
                buttons.push(b(x, y, nav, "<", page > 0, JAVA_PREVIOUS));
                buttons.push(b(x + nav + 4.0, y, nav, &cancel, true, JAVA_BACK));''', '''let back = crate::lang::get_or("sunrise.multiplayer.java_version.back", "Back");
                buttons.push(b(x, y, nav, "<", page > 0, JAVA_PREVIOUS));
                buttons.push(b(x + nav + 4.0, y, nav, &back, true, JAVA_BACK));''')
text = text.replace('"sunrise.multiplayer.java_version.title", "Server version"', '"sunrise.multiplayer.java_version.title", "Manual version"')
assert text.count("java_initial_page(") == 2
source.write_text(text, encoding="utf-8")
for locale, old, title, back in (
    ("en_us", "Server version", "Manual version", "Back"),
    ("ru_ru", "Версия сервера", "Версия вручную", "Назад"),
):
    path = root / f"crates/sunrise-client/assets/sunrise/lang/{locale}.json"
    original = path.read_text(encoding="utf-8")
    key = "sunrise.multiplayer.java_version.title"
    backkey = "sunrise.multiplayer.java_version.back"
    old_json = f'  "{key}": "{old}",'
    new_json = f'  "{key}": "{title}",\n  "{backkey}": "{back}",'
    updated = once(original, old_json, new_json)
    assert json.loads(updated)[key] == title
    assert json.loads(updated)[backkey] == back
    assert set(json.loads(updated)) == set(json.loads(original)) | {backkey}
    path.write_text(updated, encoding="utf-8")
# Compile and execute the actual two pure layout functions extracted from patched source.
def extract(name):
    match = re.search(r"(?m)^fn " + name + r"\(.*?^\}", text, re.S | re.M)
    assert match, name
    return match.group()
tests = r'''
const VERSIONS: &[(i32,&str)] = &[(778,"26.4"),(777,"26.3"),(776,"26.2"),(775,"26.1"),(774,"1.21.11"),(773,"1.21.9"),(772,"1.21.8"),(771,"1.21.6")];
#[test]
fn selected_version_visible_at_all_sizes() {
    for height in [90.0, 114.0, 160.0, 200.0, 360.0] {
        for (index, &(selected, _)) in VERSIONS.iter().enumerate() {
            let page = java_initial_page(height, VERSIONS, selected);
            let (actual, rows, pages) = java_page(height, page, VERSIONS.len());
            assert!(actual < pages);
            assert!(index >= actual * rows && index < (actual + 1) * rows);
        }
    }
}
#[test]
fn oldest_version_opens_last_page_on_small_screen() {
    assert_eq!(java_initial_page(114.0,VERSIONS,771),3);
}
#[test]
fn unknown_and_empty_use_first_page() {
    assert_eq!(java_initial_page(114.0,VERSIONS,763),0);
    assert_eq!(java_initial_page(114.0,&[],771),0);
}
#[test]
fn full_screen_allows_all_versions() {
    assert_eq!(java_initial_page(360.0,VERSIONS,771),0);
}
'''
with tempfile.TemporaryDirectory() as directory:
    path = pathlib.Path(directory) / "picker_test.rs"
    binary = pathlib.Path(directory) / "picker_test"
    path.write_text(extract("java_page") + "\n" + extract("java_initial_page") + "\n" + tests, encoding="utf-8")
    subprocess.run([rustc, "--edition=2024", "--test", str(path), "-o", str(binary)], check=True)
    subprocess.run([str(binary)], check=True)
print("Preview45 picker: actual layout functions tested; RU/EN labels and selection wiring verified.")
