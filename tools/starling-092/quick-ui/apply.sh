#!/usr/bin/env bash
# Preview 24: apply only to the fully prepared Preview 23 tree.
set -euo pipefail
tree=${1:?pass a prepared Preview tree}
here=$(cd "$(dirname "$0")" && pwd)
build="$tree/packaging/android/build_apk.py"
grep -qx 'VERSION_CODE = 23' "$build"
patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/preview24.patch"
patch --directory "$tree" --strip 1 --fuzz 0 --batch < "$here/preview24.patch"
sed -i 's/^VERSION_CODE = 23$/VERSION_CODE = 24/' "$build"
