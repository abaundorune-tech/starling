#!/usr/bin/env bash
# Studio UI with OpenGL ES Lite (code 30), after Quick UI (code 29).
set -euo pipefail
tree=${1:?pass a prepared Preview tree}
here=$(cd "$(dirname "$0")" && pwd)
build="$tree/packaging/android/build_apk.py"
grep -qx 'VERSION_CODE = 29' "$build"
patch --directory "$tree" --strip 1 --fuzz 0 --dry-run --batch < "$here/preview25.patch"
patch --directory "$tree" --strip 1 --fuzz 0 --no-backup-if-mismatch --batch < "$here/preview25.patch"
sed -i 's/^VERSION_CODE = 29$/VERSION_CODE = 30/' "$build"
