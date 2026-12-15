#!/usr/bin/env bash
# Prepare an isolated 0.9.2 integration tree. Never changes the 0.9.0 checkout.
set -euo pipefail
if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    echo "Usage: $0 NEW_DIRECTORY [pre-downloaded-v0.9.2.tar.gz]" >&2
    exit 2
fi
commit=4dd63858a1eba1ab8d52d0f5d8912eeff2ea14ef
sha=def7ed6a2f95caf8ec78eea2ec715879061590bbe910853f2c00f459cb1e1002
here=$(cd "$(dirname "$0")" && pwd)
dest=$1
if [ -e "$dest" ] || [ -L "$dest" ]; then
    echo "Destination already exists; refusing to replace it: $dest" >&2
    exit 1
fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if [ "$#" -eq 2 ]; then
    archive=$2
else
    archive=$tmp/source.tar.gz
    curl --fail --location --retry 3 --output "$archive" \
        "https://codeload.github.com/starling-client/starling/tar.gz/$commit"
fi
printf '%s  %s\n' "$sha" "$archive" | sha256sum -c -
mkdir -p "$dest"
tar -xzf "$archive" -C "$dest" --strip-components=1
patch --directory "$dest" --strip 1 --fuzz 0 --batch --no-backup-if-mismatch < "$here/galaxy-renderer.patch"
patch --directory "$dest" --strip 1 --fuzz 0 --batch --no-backup-if-mismatch < "$here/gles-lite.patch"
patch --directory "$dest" --strip 1 --fuzz 0 --batch --no-backup-if-mismatch < "$here/bedrock-raknet.patch"
patch --directory "$dest" --strip 1 --fuzz 0 --batch --no-backup-if-mismatch < "$here/foreground-tick-refactor.patch"
for guide in gles-lite-ru.md galaxy-render-diagnostics.md; do
    cp "$here/../../docs/$guide" "$dest/docs/$guide"
done
echo "Prepared experimental 0.9.2 integration in $dest"
