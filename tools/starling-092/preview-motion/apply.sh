#!/usr/bin/env bash
# Apply only to an isolated, fully prepared Preview 34 tree.
set -euo pipefail
export LC_ALL=C
here=$(cd "$(dirname "$0")" && pwd)
src=$(cd "${1:?Usage: apply.sh FRESH_PREVIEW34_TREE}" && pwd)
grep -qx 'VERSION_CODE = 34' "$src/packaging/android/build_apk.py"
(
    cd "$here"
    sha256sum --strict -c patches.sha256
    diff -u <(awk '{print $2}' patches.sha256 | grep '\.patch$' | sort) <(printf '%s\n' *.patch | sort)
)
before=$(mktemp -d)
trap 'rm -rf -- "$before"' EXIT
cp -a "$src"/. "$before"/
for patch in "$here"/*.patch; do
    git -C "$src" apply --check --whitespace=nowarn "$patch"
    git -C "$src" apply --whitespace=nowarn "$patch"
done
python3 "$here/verify-source.py" "$before" "$src"
python3 "$here/check-policy.py" "$src"
python3 "$here/check_compat.py" "$src"
python3 "$here/check_controls.py" "$src"

python3 "$here/check-launcher.py" "$src"
