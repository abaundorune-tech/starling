#!/usr/bin/env python3
"""Stage the supplied Earshot + Soundpad source as an opt-in Preview Android built-in."""
import argparse
import hashlib
from pathlib import Path, PurePosixPath
import re
import stat
import tomllib
import zipfile

MOD_SHA = "879bb0fe9db0ac238ea85610f7ea93aacf6530e910aba9c95f1e325b732f7570"
COPY = {"Cargo.toml", "README.md", "README-PROTOCOL.md", "LICENSE",
        "COPYING-mp3dec-APACHE", "COPYING-mp3dec-MIT", "COPYING-opus-rs"}
FLOW_HOOKS = {"client_chat_received", "screen_mouse_button_pressed_pre",
              "screen_mouse_dragged_pre", "screen_mouse_button_released_pre",
              "screen_key_pressed_pre", "screen_char_typed_pre"}
VOID_HOOKS = {"setting_changed", "client_packet", "client_tick_post",
              "client_player_logging_out", "render_gui_post", "render_player_post",
              "screen_render_post"}


def replace(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"Expected a single match for {old!r}; wrong source revision?")
    return text.replace(old, new, 1)


def apply(tree, archive):
    if hashlib.sha256(archive.read_bytes()).hexdigest() != MOD_SHA:
        raise ValueError("This overlay expects the supplied Earshot 2.0.13+soundpad.6 .smod")
    dest = tree / "extras/mods/earshot"
    if dest.exists():
        raise ValueError("Earshot is already staged; start with a fresh Preview tree")
    staged = {}
    with zipfile.ZipFile(archive) as z:
        seen = set()
        for item in z.infolist():
            name = item.filename
            p = PurePosixPath(name)
            mode = (item.external_attr >> 16) & 0o170000
            if (not name or p.is_absolute() or "\\" in name or ":" in name or
                    any(x in (".", "..", "") for x in name.split("/")) or
                    mode not in (0, stat.S_IFREG) or name in seen):
                raise ValueError(f"Unsafe or duplicate package entry: {name!r}")
            seen.add(name)
            if name in COPY or name in ("sunrise-mod.toml", "icon.png") or p.parts[0] in ("src", "assets"):
                staged["pack.png" if name == "icon.png" else name] = z.read(item)
    manifest = staged["sunrise-mod.toml"].decode()
    data = tomllib.loads(manifest)
    if (data["id"], data["version"], data["side"]) != ("earshot", "2.0.13+soundpad.6", "client"):
        raise ValueError("Unexpected mod identity")
    # Built-ins select their code via the factory below, not a pinned [native] SDK.
    manifest = manifest.split("\n[native]\n", 1)[0].rstrip() + "\nbuiltin = true\ndefault_enabled = false\n"
    staged["sunrise-mod.toml"] = manifest.encode()
    cargo = staged["Cargo.toml"].decode()
    cargo = replace(cargo, '.sunrise/sdk/api/crates/sunrise-mod-api" }',
                    '../../../crates/sunrise-mod-api" }\nsunrise-hooks = { path = "../../../crates/sunrise-hooks" }')
    staged["Cargo.toml"] = cargo.encode()
    src = staged["src/lib.rs"].decode()
    # Voice state is thread-local in Earshot, not account-local. Helpers share the window
    # thread in Preview; they must never touch primary voice state, even in logout callbacks.
    for name in sorted(FLOW_HOOKS | VOID_HOOKS):
        pattern = rf"(    fn {name}\([\s\S]+?\)\s*(?:-> Flow\s*)?\{{\n)"
        ret = " Flow::Continue" if name in FLOW_HOOKS else ""
        src, count = re.subn(pattern, rf"\g<1>        if sunrise_hooks::seat() != 0 {{ return{ret}; }}\n", src)
        if count != 1:
            raise ValueError(f"Expected one Earshot hook {name}, found {count}")
    # The pinned game uses a writable ClientHost on input pre-hooks.
    for name in sorted(FLOW_HOOKS - {"client_chat_received"}):
        src = replace(src, f"    fn {name}(\n        &self,\n        host: &dyn ClientHost,",
                      f"    fn {name}(\n        &self,\n        host: &mut dyn ClientHost,")
    # That hook is for hosting an SVC server, which this client package does not do.
    src, count = re.subn(r"    /// The server's tick:[\s\S]+?\n    }\n", "", src)
    if count != 1:
        raise ValueError("Earshot server hook changed")
    src = replace(src, "ScreenRenderPostEvent, ServerHost, ServerTickEvent,",
                  "ScreenRenderPostEvent,")
    src += '\npub const MANIFEST_TOML: &str = include_str!("../sunrise-mod.toml");\n'
    staged["src/lib.rs"] = src.encode()
    client = staged["src/client.rs"].decode()
    client = replace(client, 'flag("muted"), flag("deafened")',
                     'get("muted").as_deref() != Some("false"), flag("deafened")')
    staged["src/client.rs"] = client.encode()
    changes = {
        "crates/sunrise-android/Cargo.toml": (
            "starling-pad-bridge =",
            'mod-earshot = { path = "../../extras/mods/earshot" }\nstarling-pad-bridge =',
        ),
        "crates/sunrise-android/build.rs": (
            'const BUILTINS: [&str; 3] = ["inventory", "jei", "controllers"];\n'
            '/// What of a built-in\'s folder is its package (xtask\'s `BUILTIN_PACKAGE_FILES` and `_DIRS`).\n'
            'const FILES: [&str; 2] = ["sunrise-mod.toml", "pack.png"];',
            'const BUILTINS: [&str; 4] = ["inventory", "jei", "controllers", "earshot"];\n'
            '/// Package metadata and notices (when present).\n'
            'const FILES: [&str; 6] = ["sunrise-mod.toml", "pack.png", "LICENSE",\n'
            '    "COPYING-mp3dec-APACHE", "COPYING-mp3dec-MIT", "COPYING-opus-rs"];',
        ),
        "crates/sunrise-client/src/android_lib.rs": (
            '    // On by default, as on the desktop:',
            '    sunrise_mod_host::BuiltInMod {\n'
            '        manifest_toml: mod_earshot::MANIFEST_TOML,\n'
            '        hooks: mod_earshot::hooks,\n'
            '    },\n    // On by default, as on the desktop:',
        ),
        "packaging/android/build_apk.py": ("VERSION_CODE = 24", "VERSION_CODE = 25"),
    }
    lock = (tree / "Cargo.lock").read_text()
    lock = replace(lock, '[[package]]\nname = "either"\n',
                   '[[package]]\nname = "earshot-core"\nversion = "2.0.7"\n'
                   'dependencies = [\n "aes",\n "cpal",\n "getrandom 0.3.4",\n "serde_json",\n]\n\n'
                   '[[package]]\nname = "either"\n')
    lock = replace(lock, '[[package]]\nname = "moxcms"\n',
                   '[[package]]\nname = "mod-earshot"\nversion = "2.0.13+soundpad.6"\n'
                   'dependencies = [\n "earshot-core",\n "serde_json",\n "sunrise-hooks",\n "sunrise-mod-api",\n]\n\n'
                   '[[package]]\nname = "moxcms"\n')
    start = lock.index('[[package]]\nname = "sunrise-android"\n')
    end = lock.index('[[package]]', start + len('[[package]]'))
    lock = lock[:start] + replace(lock[start:end], ' "log",\n', ' "log",\n "mod-earshot",\n') + lock[end:]
    # Validate all anchors before writing anything.
    updates = {tree / file: replace((tree / file).read_text(), *pair) for file, pair in changes.items()}
    updates[tree / "Cargo.lock"] = lock
    for name, content in staged.items():
        path = dest / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)
    for path, content in updates.items():
        path.write_text(content)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tree", type=Path)
    parser.add_argument("smod", type=Path)
    args = parser.parse_args()
    apply(args.tree, args.smod)


if __name__ == "__main__":
    main()
