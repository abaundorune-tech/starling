#!/usr/bin/env bash
# Apply unfinished porting work to a disposable, pinned 0.9.2 tree only.
# This is not a complete feature restoration and must not ship as a Preview.
set -euo pipefail
root=${1:?prepared 0.9.2 source directory}
here=$(cd "$(dirname "$0")" && pwd)
for change in account-foundation.patch account-client.patch account-skins.patch verification-codec.patch \
              verification-packets.patch verification-payload.patch verification-connection.patch \
              verification-dialog-bridge.patch verification-session.patch verification-approved-writer.patch; do
    patch --directory "$root" --strip 1 --fuzz 0 --batch < "$here/$change"
done
for name in verification_nbt verification_nbt_browser verification_nbt_fields \
            verification_packet verification_trace verification_queue verification_policy verification_early verification_queued; do
    test ! -e "$root/crates/sunrise-client/src/net/$name.rs"
    cp "$here/$name.rs" "$root/crates/sunrise-client/src/net/$name.rs"
done
python3 - "$root/crates/sunrise-client/src/net.rs" <<'PY'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
s = path.read_text()
anchor = 'mod client_inbox;\n'
assert s.count(anchor) == 1
modules = ''.join(f'pub mod verification_{name};\n' for name in
    ('nbt', 'nbt_browser', 'nbt_fields', 'packet', 'trace', 'queue', 'policy', 'early', 'queued'))
path.write_text(s.replace(anchor, anchor + modules, 1))
PY
cp "$here/multiaccount_authorize.rs" "$root/crates/sunrise-client/src/multiaccount_authorize.rs"
python3 - "$root/crates/sunrise-client/src/client_lib.rs" <<'PYLIB'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
s = path.read_text()
anchor = 'pub mod accounts;'
assert s.count(anchor) == 1
path.write_text(s.replace(anchor, anchor + chr(10) + 'pub mod multiaccount_authorize;', 1))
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
test ! -e "$game/interface/verification_port.rs"
cp "$here/verification_dialogs.rs" "$game/interface/verification_port.rs"
for module in multiaccount_leader multiaccount_pack_compat multiaccount_preparation multiaccount_state multiaccount_baritone multiaccount_movement; do
    test ! -e "$game/runtime/$module.rs"
    cp "$here/$module.rs" "$game/runtime/$module.rs"
done
python3 - "$game/client_side.rs" <<'PYGAME'
import pathlib, sys
path = pathlib.Path(sys.argv[1])
s = path.read_text()
anchor = '#[path = "interface/dialogs.rs"]' + chr(10) + 'pub(in crate::game) mod dialogs;'
addition = chr(10).join(['', '#[path = "interface/verification_port.rs"]', 'pub(in crate::game) mod verification_port;',
    '#[path = "runtime/multiaccount_leader.rs"]', 'pub(in crate::game) mod multiaccount_leader;',
    '#[path = "runtime/multiaccount_pack_compat.rs"]', 'pub(in crate::game) mod multiaccount_pack_compat;',
    '#[path = "runtime/multiaccount_preparation.rs"]', 'pub(in crate::game) mod multiaccount_preparation;',
    '#[path = "runtime/multiaccount_state.rs"]', 'pub(in crate::game) mod multiaccount_state;',
    '#[path = "runtime/multiaccount_baritone.rs"]', 'pub(in crate::game) mod multiaccount_baritone;',
    '#[path = "runtime/multiaccount_movement.rs"]', 'pub(in crate::game) mod multiaccount_movement;'])
assert s.count(anchor) == 1
path.write_text(s.replace(anchor, anchor + addition, 1))
PYGAME
echo 'Applied incomplete foundations only; these do not activate the features.'
