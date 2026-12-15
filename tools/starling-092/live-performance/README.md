# Starling Preview 29 (experimental)

This overlay requires the effective Preview 28 tree and increments the Android
version code to 29 without changing the app ID or signing key. The Android
workflow uses the `fast` Cargo profile for Preview 29, not the iteration-only
`quick` profile. A comparison to Preview 28 includes the difference in compiler
optimization as well as code changes.

- **Play deck:** shortcuts to 3D resolution, renderer, profile and background
  session. The FPS shortcut can lower the active profile's scale to 67% before
  Play, and restore the old setting while the preset still applies. Lowering
  resolution reduces GPU work at the cost of a softer image; it does not set FPS.
- **Pause → Live performance:** Economy (30 FPS cap), Balanced (45), and High FPS
  (90). Pick a profile to inspect it, then apply, undo, or reset. Presets only
  override the current main client's FPS cap, particle level and entity shadows.
  They do not rewrite saved settings, load native patches, alter server settings,
  or change renderer/driver. The requested cap is not guaranteed device FPS.
- **Chunk uploads:** on Android automatic multi-mesh bursts use the existing
  nearest-first budget. Desktop and manually chosen budgets are unchanged;
  the queue still lets one expensive upload make progress.
- **Stats HUD:** in-game triple-finger tap (enable the gesture in touch controls
  if needed). The frame window resets when shown. The HUD shows FPS, 1% low and
  p50/p95 milliseconds. It does not report synthetic FPS.

## Compare on a phone without a PC

Use a test world and a matching route, identical renderer, resolution, distance,
shaders, display refresh and FPS cap. Keep battery and temperature conditions
similar. Reset the HUD after warmup, sample 30–45 s, and capture a screenshot.
Measure a stationary scene and a chunk-streaming route separately. Preview 28
does not display both percentiles, so compare only shared metrics across the
two builds unless you have equivalent frame samples. Separately test that
selecting a profile changes nothing until Apply, that Undo restores the prior
profile, and that leaving and reopening the app brings back saved settings.
No physical device was available for build verification.
