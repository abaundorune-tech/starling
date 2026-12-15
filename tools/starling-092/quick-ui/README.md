# Starling Preview with Quick UI and OpenGL ES Lite (experimental, code 29)

- Earshot Settings expands quick switches in the same menu. Android Mods show
  boolean mod settings inline, with a separate full page for detailed controls.
  Existing game buttons and sliders use Material 3 color roles and shape on
  Android; mod-supplied artwork, focus and hit targets are preserved.
- Soundpad → Web opens an embedded HTTPS browser with search, tabs-free
  navigation, refresh and website playback. Page audio plays locally. For a
  supported direct Freesound/Wikimedia audio URL, copy the link and choose it
  explicitly in Soundpad → Online to send it in voice chat. No generic web
  audio capture, JavaScript bridge, or access to local files.
- Follow uses the clone's tracked player position, waits when tracking hasn't
  caught up, and pauses through local menus. Real deaths, dimension changes
  and connection changes retain their guards. Background clones now advance
  their own path; switching away clears their stale local pause/dashboard
  without dismissing a server dialog. Help and Status don't interrupt Mirror.
- Phone test: join a local server with two accounts, pick the active player
  for Follow, pause/reopen the dashboard, switch between accounts and walk,
  turn and jump with Mirror enabled. Also verify the browser Back/Close and
  the new switches on a compact screen. No claim of live Android/LAN validation.
