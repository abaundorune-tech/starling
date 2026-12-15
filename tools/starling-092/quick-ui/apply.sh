#!/usr/bin/env bash
# Apply Quick UI only after the Clone Chorus overlay.
set -euo pipefail
tree=${1:?pass a prepared Preview tree}
here=$(cd "$(dirname "$0")" && pwd)
build="$tree/packaging/android/build_apk.py"
grep -qx 'VERSION_CODE = 28' "$build"
patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/preview24.patch"
patch --directory "$tree" --strip 1 --fuzz 0 --batch --no-backup-if-mismatch < "$here/preview24.patch"
sed -i 's/^VERSION_CODE = 28$/VERSION_CODE = 29/' "$build"
