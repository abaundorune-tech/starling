# Starling Preview 30: launcher redesign (experimental)

This overlay requires the effective Preview 29 tree and advances the Android
version code to 30. It keeps the Preview app ID, signing certificate, profile
storage, cold-start launcher, and explicit Play action. The build remains ARM64
and uses the `fast` Cargo profile.

- Main screen: a lightweight geometric hero, prominent Play action, profile and
  renderer context, direct FPS access, and background-session toggle.
- Navigation: bottom dock in portrait, adaptive rail in landscape, and fixed
  chrome with independent scroll ownership. No looping decorative animation.
- Settings: background and reduced-motion switches on the overview; motion only
  changes after the setting is saved. Profile creation and deletion are clearer.
- Accounts and wardrobe: fitted content, more Russian labels, larger targets
  and a clear center for rotating skins.
- Soundpad: preview a supported clip locally or explicitly send it to game voice.
  Ordinary website audio is still local. The physical microphone is not used
  for local clip previews.

Run `python3 tools/starling-092/launcher-redesign/check_launcher.py PREPARED_TREE`
on the effective Preview 30 checkout. This host test does not run Android or
measure FPS. Verify the update on a test profile or with a verified backup:
cold launch, rotate with a settings page or wardrobe open, switch profiles,
home/return, and compare local vs voice playback with a second listener. Use
the same world and graphics settings for performance comparisons.
