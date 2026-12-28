# Native Material 3 clone settings GUI
Base: exact commit 598a55085f79b40a7ef0d006384cd0ff0e92c056; patch 18 passed Android ARM64 type-check.
Patch 19:
- Camera / Controls / HUD & accessibility sections. Graphical bounded numeric sliders, Material switches, indicator choice, per-field inherit checkbox, Apply and Back without saving.
- Native local Dialog Custom payload validates full group and exact profile/leader; invalid/incomplete groups never write; untouched groups are preserved.
- Scroll-safe phone/tablet layout with distinct targets, existing keyboard/D-pad/drag paths, pinned Apply where it fits; Material toggle respects existing global MD3 choice. Navigation status panel gets same local sheet chrome.
- 24 EN/RU new strings; existing translations unchanged.
- 14 preference/form tests + 3 session epoch tests + 2 geometry tests locally; patch forward/reverse checks. Prior v1/v2 stores unchanged.
- Android type-check pending. No physical-device rendering validation and no APK release. No new bot/game automation commands.
