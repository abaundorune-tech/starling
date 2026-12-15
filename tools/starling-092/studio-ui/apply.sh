#!/usr/bin/env bash
# Preview 25: apply after the Preview 24 overlay.
set -euo pipefail
tree=${1:?pass a prepared Preview tree}
here=$(cd "$(dirname "$0")" && pwd)
build="$tree/packaging/android/build_apk.py"
grep -qx 'VERSION_CODE = 24' "$build"
patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/preview25.patch"
patch --directory "$tree" --strip 1 --fuzz 0 --batch < "$here/preview25.patch"
sed -i 's/^VERSION_CODE = 24$/VERSION_CODE = 25/' "$build"
