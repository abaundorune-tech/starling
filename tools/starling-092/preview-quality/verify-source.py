#!/usr/bin/env python3
"""Check exact Preview identity and protect the 32 upgrade/storage boundaries."""
import hashlib
import pathlib
import re
import sys
import xml.etree.ElementTree as ET
b,p = [pathlib.Path(x) for x in sys.argv[1:]]
def read(t,f): return (t/f).read_text(encoding="utf-8")
def body(s, pattern):
    m=re.search(pattern,s,re.M)
    assert m,pattern
    begin=m.start()
    end=s.find('\n}',m.end())
    assert end!=-1
    return s[begin:end+2]
def java_method(s,name):
    start=re.search(r'^    (?:private |public |protected )?(?:static )?[^\n{]+\b'+name+r'\([^\n]*\)\s*\{',s,re.M)
    assert start,name
    end=s.find('\n    }',start.end())
    assert end!=-1,name
    return s[start.start():end+6]
apk="packaging/android/build_apk.py"
assert re.search(r'^VERSION_CODE = 34$', read(p,apk),re.M)
files=[
 "Cargo.lock",
 "crates/sunrise-client/src/ha_launcher/launch_route.rs",
 "packaging/android/AndroidManifest.xml",
 *("packaging/android/java/io/github/juanluci/starling/"+x+".java" for x in ("BackgroundSessionService","GameFolder","GameFolderProvider","LauncherActivity","RestartActivity","SunriseImport","UpdateProvider")),
]
for f in files:
    assert (b/f).read_bytes() == (p/f).read_bytes(), f
android="crates/sunrise-client/src/android.rs"
for method in ("game_folder","adopt_horizon_names"):
    pattern=r'^fn '+method+r'\('
    assert body(read(b,android),pattern)==body(read(p,android),pattern),method
j="packaging/android/java/io/github/juanluci/starling/StarlingActivity.java"
assert java_method(read(b,j),"sharedFolder")==java_method(read(p,j),"sharedFolder"),"sharedFolder changed"
a=ET.fromstring(read(p,"packaging/android/AndroidManifest.xml"))
assert a.tag=="manifest" and a.get("package")=="@APPLICATION_ID@"
print("Preview 34: package template, launch handoff, data paths and Android manifest preserved")

launcher = p / "crates/sunrise-client/src/ha_launcher"
assert not (launcher / "art/starling-hero.webp").exists(), "synthetic hero is still shipped"
assert not any("starling-hero.webp" in f.read_text(encoding="utf-8") for f in launcher.glob("*.rs")), "hero reference retained"
print("Generated launcher illustration and source references removed")
