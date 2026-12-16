#!/usr/bin/env bash
# Read-only fetches of pinned, public source tarballs, into a new owned directory.
set -euo pipefail
[ "$#" -eq 1 ] || { echo "Usage: $0 NEW_DIRECTORY" >&2; exit 2; }
mkdir -- "$1"
cd -- "$1"
curl -fLSs --retry 3 --max-time 300 \
  https://codeload.github.com/abaundorune-tech/starling/tar.gz/f591428dbe8387ff0039c4d0f47fc08e458a94d1 -o fork.tar.gz
curl -fLSs --retry 3 --max-time 300 \
  https://codeload.github.com/starling-client/starling/tar.gz/4dd63858a1eba1ab8d52d0f5d8912eeff2ea14ef -o upstream.tar.gz
printf '%s  %s\n' \
  6d5f2ef06e4b9fde217b7d1958b08f3e58311d85d6dbc7f94a7ee0dd4b664ac4 fork.tar.gz \
  def7ed6a2f95caf8ec78eea2ec715879061590bbe910853f2c00f459cb1e1002 upstream.tar.gz |
  sha256sum -c -
