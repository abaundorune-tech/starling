#!/usr/bin/env bash
# Install the optional Material 3 UI on the disposable 0.9.2 integration tree.
set -euo pipefail
tree=${1:?pass a prepared Preview 0.9.2 tree}
here=$(cd "$(dirname "$0")" && pwd)
build="$tree/packaging/android/build_apk.py"
grep -Eq '^VERSION_CODE = (19|20)$' "$build"
patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/game.patch"
if [ -f "$tree/extras/mods/earshot/sunrise-mod.toml" ]; then
    patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/earshot.patch"
fi
patch --directory "$tree" --strip 1 --fuzz 0 --batch < "$here/game.patch"
if [ -f "$tree/extras/mods/earshot/sunrise-mod.toml" ]; then
    patch --directory "$tree" --strip 1 --fuzz 0 --batch < "$here/earshot.patch"
fi
sed -i -E 's/^VERSION_CODE = (19|20)$/VERSION_CODE = 21/' "$build"
