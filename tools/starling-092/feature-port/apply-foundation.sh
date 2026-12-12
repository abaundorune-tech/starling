#!/usr/bin/env bash
# Apply unfinished porting work to a disposable, pinned 0.9.2 tree only.
# This is not a complete feature restoration and must not ship as a Preview.
set -euo pipefail
root=${1:?prepared 0.9.2 source directory}
here=$(cd "$(dirname "$0")" && pwd)
for change in account-foundation.patch account-client.patch verification-codec.patch \
              verification-packets.patch verification-payload.patch; do
    patch --directory "$root" --strip 1 --fuzz 0 --batch < "$here/$change"
done
for name in verification_nbt verification_nbt_browser verification_nbt_fields \
            verification_packet verification_trace verification_queue verification_policy; do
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
    ('nbt', 'nbt_browser', 'nbt_fields', 'packet', 'trace', 'queue', 'policy'))
path.write_text(s.replace(anchor, anchor + modules, 1))
PY
echo 'Applied incomplete foundations only; these do not activate the features.'
