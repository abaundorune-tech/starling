# Starling 0.9.2 integration

The working branch remains based on the 0.9.0 checkout. This integration prepares
an **isolated** copy of upstream Starling v0.9.2, commit
`4dd63858a1eba1ab8d52d0f5d8912eeff2ea14ef`, using its pinned archive SHA-256.
It does not merge upstream into this checkout.

`tools/starling-092/prepare.sh NEW_DIRECTORY [ARCHIVE]` applies the Galaxy A16
renderer, OpenGL ES Lite, diagnostics, the offline RakNet opener and the
foreground tick refactor. The 0.9.1 patch files are copied into this directory
so changes to the older integration cannot silently alter a 0.9.2 build. The
renderer patches apply with zero fuzz. `sunrise-092-check.yml` requires a
software Vulkan terrain readback and a separate Mesa OpenGL ES 3.0 readback.
Neither measures FPS or thermal behavior on a phone.

## ARM64 test build with resource export and the experimental account port

Use a fresh destination outside this checkout with JDK 25, Rust with
`rust-src` and `aarch64-linux-android`, cargo-ndk 3.5.4, Android SDK 36,
Build Tools 35.0.0 and NDK 28.2.13676358. Run from the fork root.
Choose `base` (code 24), `quick` (29) or `studio` (30). The latter two
include the bundled Earshot module, which starts disabled.

```bash
set -euo pipefail
variant=studio
tree="$(mktemp -d)/starling"
tools=tools/starling-092
bash "$tools/prepare.sh" "$tree"
python3 "$tools/resource-export/apply.py" "$tree"
bash "$tools/feature-port/apply-foundation.sh" "$tree"
if [[ $variant == quick || $variant == studio ]]; then
    python3 "$tools/earshot/apply.py" "$tree" "$tools/earshot/earshot.smod"
    for extra in material-ui sound-web clone-chorus quick-ui; do
        bash "$tools/$extra/apply.sh" "$tree"
    done
    if [[ $variant == studio ]]; then
        bash "$tools/studio-ui/apply.sh" "$tree"
    fi
fi
bash "$tools/feature-port/test-workers.sh" "$tree"
(cd "$tree" && python3 packaging/android/build_apk.py --abi arm64-v8a --profile quick --dev)
apk="$tree/target/android/starling-dev-0.9.2-arm64-v8a.apk"
python3 "$tools/check-renderer-apk.py" "$apk"
printf '%s\n' "$apk"
```

The local Dev package uses separate app storage and a development key.
Keep the same signing key to update an existing Dev installation. The
experimental integration uses versionCodes 24 through 30. A Preview upgrade also requires
the original Preview signing key and package ID. The release gate stays in
place. Use disposable worlds and avoid real accounts during testing. The
[Russian device guide](gles-lite-ru.md) covers the launcher, recovery shortcut
and on-device renderer check.

Bedrock login/translation and background play are **not implemented in this
Preview**. The offline RakNet opener is not a working Bedrock session. An
experimental, explicitly opt-in background loop can be prepared independently
with `prepare-background-experiment.sh`; it is excluded from the Preview build,
is not safe for player data and has not passed on-device/server testing. See
`tools/starling-092/background/README.md`.
