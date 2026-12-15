#!/usr/bin/env bash
# Preview 30: apply after the Preview 29 overlay.
set -euo pipefail
tree=${1:?pass a prepared Preview tree}
here=$(cd "$(dirname "$0")" && pwd)
build="$tree/packaging/android/build_apk.py"
grep -qx 'VERSION_CODE = 29' "$build"
patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/preview30.patch"
patch --directory "$tree" --strip 1 --fuzz 0 --batch < "$here/preview30.patch"
sed -i 's/^VERSION_CODE = 29$/VERSION_CODE = 30/' "$build"
