#!/usr/bin/env bash
# Preview 29: apply after the Preview 28 overlay.
set -euo pipefail
tree=${1:?pass a prepared Preview tree}
here=$(cd "$(dirname "$0")" && pwd)
build="$tree/packaging/android/build_apk.py"
grep -qx 'VERSION_CODE = 28' "$build"
patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/preview29.patch"
patch --directory "$tree" --strip 1 --fuzz 0 --batch < "$here/preview29.patch"
sed -i 's/^VERSION_CODE = 28$/VERSION_CODE = 29/' "$build"
