#!/usr/bin/env bash
# Apply only after both Earshot and the Material 3 overlay. The tree is disposable.
set -euo pipefail
tree=${1:?pass a prepared Preview tree}
here=$(cd "$(dirname "$0")" && pwd)
build="$tree/packaging/android/build_apk.py"
grep -qx 'VERSION_CODE = 26' "$build"
test -f "$tree/extras/mods/earshot/sunrise-mod.toml"
patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/online.patch"
patch --directory "$tree" --strip 1 --fuzz 0 --batch < "$here/online.patch"
sed -i 's/^VERSION_CODE = 26$/VERSION_CODE = 27/' "$build"
