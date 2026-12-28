# Manual multiaccount reliability checkpoint
Base: Preview 42 plus reviewed protocol 771 (1.21.6) patch, branch preview-quarry-legacy-43 at 47235d5dbe7e15f72c2fa2a4db81c57f69033714.
This patch is not a signed release and does not change package name, version code, online authorization, or movement/chat automation.
- Per-profile FOV, mouse sensitivity and view bobbing saved atomically in a separate sidecar; reset to baseline captured on helper creation. No global Settings::load/save in the new editor. Ordinary profile and host settings untouched.
- Manual view/inventory buttons bind to exact connection serial, checked again by display owner; stale snapshots and camera references invalidated on disconnect/reconnect; show loading instead of fabricated empty inventory.
- Inventory opens through standard client screen guards.
- Required resource packs remain declined for helpers pending separate resource isolation; report the reason, not a generic connection failure.
Local proof: 9/9 standalone Rust tests, EN/RU translation parity (11 keys), forward/reverse patch checks.
Pending: Android-target type check, physical device and normal local private server handoff/inventory/reconnect tests; no claim of live runtime validation or pack support.
