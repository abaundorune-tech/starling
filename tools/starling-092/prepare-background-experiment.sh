#!/usr/bin/env bash
# Developer-only experiment. NEVER use for the Preview/release APK.
# This does not establish the safety of running packet/tick handlers without a surface.
set -euo pipefail
if [ "$#" -ne 1 ]; then
    echo "Usage: $0 NEW_DIRECTORY" >&2
    exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
"$here/prepare.sh" "$1"
cp "$here/background/pacer.rs" "$1/crates/sunrise-client-gameplay/src/game/runtime/window_handler/background_pacer.rs"
patch --directory "$1" --strip 1 --fuzz 0 --batch < "$here/background/background-ticks.patch"
cp "$here/background/service/GameBackgroundService.java" "$here/background/service/VisibleServiceGate.java" "$1/packaging/android/java/io/github/juanluci/starling/"
cp -R "$here/background/service/res/." "$1/packaging/android/res/"
patch --directory "$1" --strip 1 --fuzz 0 --batch < "$here/background/service/service-integration.patch"
patch --directory "$1" --strip 1 --fuzz 0 --batch < "$here/background/per-tick-guard.patch"
patch --directory "$1" --strip 1 --fuzz 0 --batch < "$here/background/service/turn-admission.patch"
echo 'Prepared experimental source ONLY. No player-ready APK has been built.'
echo 'To compile the experimental branch set STARLING_EXPERIMENTAL_BACKGROUND_TICKS=1.'
