#!/usr/bin/env bash
# Apply unfinished porting work to a disposable, pinned 0.9.2 tree only.
# This is not a complete feature restoration and must not ship as a Preview.
set -euo pipefail
root=${1:?prepared 0.9.2 source directory}
here=$(cd "$(dirname "$0")" && pwd)
for change in multiaccount-camera-gpu.patch multiaccount-camera-size.patch account-foundation.patch account-client.patch account-skins.patch multiaccount-runtime-primitives.patch multiaccount-ui-wiring.patch multiaccount-options-turn.patch multiaccount-launch-options.patch multiaccount-agent-cancel.patch multiaccount-event-loop.patch multiaccount-bot-wiring.patch multiaccount-global-isolation.patch multiaccount-presence-scope.patch multiaccount-camera-frame.patch multiaccount-camera-dialog.patch multiaccount-reload-barrier.patch multiaccount-mirror-wiring.patch multiaccount-skin-scope.patch multiaccount-window-routing.patch multiaccount-controls.patch multiaccount-appearance-guard.patch multiaccount-appearance-safety.patch multiaccount-registry-scope.patch multiaccount-options-safety.patch multiaccount-seat-reset.patch multiaccount-script-scope.patch multiaccount-connection-cancel.patch multiaccount-network-drain.patch; do
    patch --directory "$root" --strip 1 --fuzz 0 --batch --no-backup-if-mismatch < "$here/$change"
done
test ! -e "$root/crates/sunrise-hooks/src/helper_workers.rs"
cp "$here/helper_workers.rs" "$root/crates/sunrise-hooks/src/helper_workers.rs"
cp "$here/multiaccount_authorize.rs" "$root/crates/sunrise-client/src/multiaccount_authorize.rs"
python3 - "$root/crates/sunrise-client/src/client_lib.rs" <<'PYLIB'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
s = path.read_text()
anchor = 'pub mod accounts;'
assert s.count(anchor) == 1
path.write_text(s.replace(anchor, anchor + chr(10) + '#[cfg(target_os = "android")]' + chr(10) + 'pub mod multiaccount_authorize;', 1))
PYLIB
python3 - "$root" "$here" <<'PYLANG'
import json, pathlib, sys
root, here = map(pathlib.Path, sys.argv[1:])
for locale in ('en_us', 'ru_ru'):
    target = root / 'crates/sunrise-client/assets/sunrise/lang' / (locale + '.json')
    existing = json.loads(target.read_text())
    incoming = json.loads((here / 'lang' / (locale + '.json')).read_text())
    for key, value in incoming.items():
        if key in existing and existing[key] != value:
            raise SystemExit('refusing to overwrite existing translation: ' + key)
        existing[key] = value
    target.write_text(json.dumps(existing, ensure_ascii=False, indent=2) + chr(10))
PYLANG
game="$root/crates/sunrise-client-gameplay/src/game"
for module in multiaccount_leader multiaccount_pack_compat multiaccount_preparation multiaccount_state multiaccount_baritone multiaccount_movement multiaccount_chat_commands multiaccount_manager multiaccount_turn multiaccount_seats multiaccount_session multiaccount_follow multiaccount_runtime multiaccount_bot multiaccount_mirror multiaccount_renderer multiaccount_render_lifecycle multiaccount_shared multiaccount_display multiaccount_camera; do
    test ! -e "$game/runtime/$module.rs"
    cp "$here/$module.rs" "$game/runtime/$module.rs"
done
python3 - "$game/client_side.rs" <<'PYGAME'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
s = path.read_text()
anchor = '#[path = "interface/dialogs.rs"]' + chr(10) + 'pub(in crate::game) mod dialogs;'
addition = chr(10).join(['',
    '#[path = "runtime/multiaccount_leader.rs"]', 'pub(in crate::game) mod multiaccount_leader;',
    '#[path = "runtime/multiaccount_pack_compat.rs"]', 'pub(in crate::game) mod multiaccount_pack_compat;',
    '#[path = "runtime/multiaccount_preparation.rs"]', 'pub(in crate::game) mod multiaccount_preparation;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_state.rs"]', 'pub(in crate::game) mod multiaccount_state;',
    '#[path = "runtime/multiaccount_baritone.rs"]', 'pub(in crate::game) mod multiaccount_baritone;',
    '#[path = "runtime/multiaccount_movement.rs"]', 'pub(in crate::game) mod multiaccount_movement;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_chat_commands.rs"]', 'pub(in crate::game) mod multiaccount_chat_commands;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_manager.rs"]', 'pub(in crate::game) mod multiaccount_manager;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_turn.rs"]', 'pub(in crate::game) mod multiaccount_turn;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_seats.rs"]', 'pub(in crate::game) mod multiaccount_seats;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_session.rs"]', 'pub(in crate::game) mod multiaccount_session;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_follow.rs"]', 'pub(in crate::game) mod multiaccount_follow;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_runtime.rs"]', 'pub(in crate::game) mod multiaccount_runtime;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_bot.rs"]', 'pub(in crate::game) mod multiaccount_bot;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_mirror.rs"]', 'pub(in crate::game) mod multiaccount_mirror;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_renderer.rs"]', 'pub(in crate::game) mod multiaccount_renderer;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_render_lifecycle.rs"]', 'pub(in crate::game) mod multiaccount_render_lifecycle;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_shared.rs"]', 'pub(in crate::game) mod multiaccount_shared;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_display.rs"]', 'pub(in crate::game) mod multiaccount_display;',
    '#[cfg(target_os = "android")]',
    '#[path = "runtime/multiaccount_camera.rs"]', 'pub(in crate::game) mod multiaccount_camera;'])
assert s.count(anchor) == 1
path.write_text(s.replace(anchor, anchor + addition, 1))
PYGAME
# The previous experimental builds used codes 19–23. Keep the Lite upgrade
# installable over that build with the same Preview certificate.
python3 - "$root/packaging/android/build_apk.py" <<'PYVERSION'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
s = path.read_text()
assert s.count('VERSION_CODE = 17') == 1, 'resource export must be applied first'
path.write_text(s.replace('VERSION_CODE = 17', 'VERSION_CODE = 24', 1))
PYVERSION
echo 'Applied unfinished feature integration to a disposable tree; do not distribute it.'
