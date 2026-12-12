#!/usr/bin/env bash
# Prepare an isolated 0.9.1 integration tree. Never changes the 0.9.0 checkout.
set -euo pipefail
if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    echo "Usage: $0 NEW_DIRECTORY [pre-downloaded-v0.9.1.tar.gz]" >&2
    exit 2
fi
commit=8eb271b31629aa7941618596b70ca93fc576fcb5
sha=96f42d43c63d5d5e510a781536aeac2cfd5a1517e24b7867c73ce05415d1130a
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
patch --directory "$dest" --strip 1 --fuzz 0 --batch < "$here/galaxy-renderer.patch"
patch --directory "$dest" --strip 1 --fuzz 0 --batch < "$here/bedrock-raknet.patch"
patch --directory "$dest" --strip 1 --fuzz 0 --batch < "$here/foreground-tick-refactor.patch"
echo "Prepared experimental 0.9.1 integration in $dest"
