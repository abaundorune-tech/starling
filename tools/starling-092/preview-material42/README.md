# Starling Preview 42 — Material 3 (MD3)

A visual update to the signed 0.9.2 Preview 41 line, with existing package ID and signing identity. It is not an R6.dev application or a transport feature update.

- Launcher Settings → "Material 3 style" / «Стиль Material 3».
- In game: Options → Accessibility → the same toggle.
- Default is the previous Material appearance; turn it off to return to classic (flat / vanilla-style) surfaces and controls. Toggle takes effect at once, with shared app-wide persistence across launcher/game processes. A failed save keeps the old setting.
- Revised R6-style header, capsule Play control, selected rail/dock state, rounded controls, keyboard focus/contrast, touch-safe main menu and server list. The pause and clone panels retain safe geometry, camera and all existing actions in both styles.
- Accounts, saves, the Android package/manifest, network transport and protocol gates are unchanged (versionCode only changes 41→42). No old Minecraft protocol was enabled by this UI patch.

Apply 15-md3-toggle.patch only after exact Preview41 layers 11–14; check checksums. The separate CI workflow rebuilds from the same pinned source, tests code, and verifies the APK before signing with the existing Preview certificate.

Local host acceptance: 42 extracted actual launcher-entry tests, four cold-launch persistence transitions; 9 actual renderer/persistence/geometry tests, 3 title/menu tests and 2 pause/clone paint tests, protected-path guard (20 paths / 279 files) and bundled-font/contrast/geometry checks. These suites overlap; do not add all counts as independent. Device installation, physical touch, live screenshots and measured FPS are not verified before an Android test.
