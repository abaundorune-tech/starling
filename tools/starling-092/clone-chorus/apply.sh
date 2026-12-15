#!/usr/bin/env bash
# Apply only after the Preview 22 online Soundpad overlay.
set -euo pipefail
tree=${1:?pass a prepared Preview tree}
here=$(cd "$(dirname "$0")" && pwd)
build="$tree/packaging/android/build_apk.py"
grep -qx 'VERSION_CODE = 22' "$build"
test -f "$tree/extras/mods/earshot/src/web.rs"
patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/chorus.patch"
patch --directory "$tree" --strip 1 --fuzz 0 --batch < "$here/chorus.patch"
sed -i 's/^VERSION_CODE = 22$/VERSION_CODE = 23/' "$build"
