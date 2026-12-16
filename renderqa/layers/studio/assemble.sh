#!/usr/bin/env bash
# Assemble verified source only. No package build, credentials or external writes.
set -euo pipefail
if [ "$#" -ne 3 ]; then
    echo "Usage: bash assemble.sh FORK_TARBALL UPSTREAM_092_TARBALL NEW_OUTPUT_DIR" >&2
    exit 2
fi
pack=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
fork=$(realpath -- "$1")
upstream=$(realpath -- "$2")
out=$(realpath -m -- "$3")
fork_tree="${out}.fork"
if [ -e "$out" ] || [ -L "$out" ] || [ -e "$fork_tree" ] || [ -L "$fork_tree" ]; then
    echo "Refusing to overwrite an existing output or adjacent fork tree." >&2
    exit 1
fi
(cd "$pack" && sha256sum -c overlays.sha256)
printf '%s  %s\n' 6d5f2ef06e4b9fde217b7d1958b08f3e58311d85d6dbc7f94a7ee0dd4b664ac4 "$fork" | sha256sum -c -
printf '%s  %s\n' def7ed6a2f95caf8ec78eea2ec715879061590bbe910853f2c00f459cb1e1002 "$upstream" | sha256sum -c -
mkdir "$fork_tree"
tar --no-same-owner --no-same-permissions -xzf "$fork" -C "$fork_tree" --strip-components=1
# Stage 1 contains a unified diff as a file; its blank context lines
# deliberately contain one space. Preserve the fingerprinted bytes.
git -C "$fork_tree" apply --check --whitespace=nowarn "$pack/overlays/00-studio-stage1.patch"
git -C "$fork_tree" apply --whitespace=nowarn "$pack/overlays/00-studio-stage1.patch"
tools="$fork_tree/tools/starling-092"
earshot="$tools/earshot/earshot.smod"
printf '%s  %s\n' 879bb0fe9db0ac238ea85610f7ea93aacf6530e910aba9c95f1e325b732f7570 "$earshot" | sha256sum -c -
bash "$tools/prepare.sh" "$out" "$upstream"
python3 "$tools/resource-export/apply.py" "$out"
bash "$tools/feature-port/apply-foundation.sh" "$out"
python3 "$tools/earshot/apply.py" "$out" "$earshot"
for layer in material-ui sound-web clone-chorus quick-ui studio-ui; do
    bash "$tools/$layer/apply.sh" "$out"
done
for step in 10-raster-and-motion-v2 20-menu-music 30-gameplay-v2 40-gles-upload-v2 50-recent-profile-v2 60-offline-menu-search-v2; do
    p="$pack/overlays/$step.patch"
    git -C "$out" apply --check --whitespace=error "$p"
    git -C "$out" apply "$p"
done
grep -qx 'VERSION_CODE = 30' "$out/packaging/android/build_apk.py"
printf '%s  %s\n' eb9d8f662fb4e84bc818aa5fae049d5f3b542744af445f2090430624b55f786a "$out/Cargo.lock" | sha256sum -c -
printf 'Prepared Dev Studio source: %s\n' "$out"
