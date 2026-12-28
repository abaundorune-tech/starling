# Six-reviewer clone GUI polish
Base: exact 4a59b8ca437b3484f8a720667c18163190a52f5e; patch19 Android ARM64 type-check passed in run 52276816019.
Patch 20 combines six independent reviews:
1. UX: static Cancel/Escape returns to overview unsaved, per-section counts, explicit one-profile reset confirmation, clear inherited defaults.
2. Layout: touch scrollbar gutter, visible rows under IME and mouse utility rail, long-label overflow for MD3 on/off, tested DPI/viewport combinations.
3. Storage: bounded collision retry, never remove an unowned temporary file, preserve old settings after failed write, v1/v2 tests.
4. Session: Return to host stores rendered connection serial, requires matching live session and checks again at execution; no stale click switches to a newly logged-in player.
5. Localization: consistent concise RU/EN controls, save/cancel and inheritance explanation; placeholder parity.
6. Regression: compile actual form-builder, Action::click and form-value functions with isolated game/Text/NBT fixtures; 464 valid values, 72 inheritance masks, 52 invalid/missing fields rejected, three sequential group saves preserve other profile/groups, 11 static wiring checks.
Merged exact unit suite: 18 preference + 5 epoch + 5 geometry = 28/28. UX harness: 19/19 including 18 repeated unit tests and one isolated entry-point fixture. No gameplay automation added. Android check pending; a physical phone and private local multiplayer handoff still need verification. No APK/release produced.
