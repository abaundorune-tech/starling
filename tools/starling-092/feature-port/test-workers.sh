#!/usr/bin/env bash
# Host-side regression tests on the actual files installed into the 0.9.2 tree.
# No SDK, accounts, external network, credentials or APK are required.
set -euo pipefail
root=${1:?pass a prepared feature-port tree}
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp -r "$root/crates/sunrise-hooks/src" "$tmp/src"
mkdir "$tmp/src/game"
for unit in seats leader pack_compat preparation mirror movement shared; do
  cp "$root/crates/sunrise-client-gameplay/src/game/runtime/multiaccount_$unit.rs" "$tmp/src/game/"
done
cp "$here/worker_tests.rs" "$tmp/src/game/mod.rs"
cat >> "$tmp/src/lib.rs" <<'RS'

extern crate self as sunrise_hooks;
#[allow(dead_code)]
mod game;
RS
rustc --edition=2024 --test "$tmp/src/lib.rs" -o "$tmp/check"
# Process-local hook registration and seat state must not leak between suites.
"$tmp/check" --test-threads=1 --skip 'game::'
"$tmp/check" --test-threads=1 --ignored --skip 'game::'
"$tmp/check" --test-threads=1 'game::'

# Exercise the exact render handoff code installed by the feature port.
cp "$root/crates/sunrise-client-gameplay/src/game/runtime/multiaccount_render_lifecycle.rs" "$tmp/"
cp "$here/render_lifecycle_tests.rs" "$tmp/"
rustc --edition=2024 --test "$tmp/render_lifecycle_tests.rs" -o "$tmp/render-lifecycle"
"$tmp/render-lifecycle"
