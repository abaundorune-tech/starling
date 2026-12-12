# Starling 0.9.1 migration: integration notes

Status: **not migrated**. The working branch is still based on Starling 0.9.0.
Do not distribute an APK from it as 0.9.1, or remove the 0.9.0 renderer to make
an upstream update appear complete. Keep player data, signing material and mod
compatibility in mind; test upgrades and backups on a device.

The upstream 0.9.1 tag points to commit
`8eb271b31629aa7941618596b70ca93fc576fcb5`. Its Sunrise workspace is substantially
reorganized, so an automatic merge or a simple package rename is not a safe port.
The existing branch commits remain the source for the custom changes.

## Custom renderer and diagnostics

Port and test these together, not just their settings:

- Galaxy A16 terrain shader, pipeline creation, device checks and frame fallback;
  the 0.9.1 implementation is split between `sunrise-client-render/src/gfx/renderer.rs`,
  `renderer_construction.rs`, and `draw_frame.rs`.
- Settings persistence and separate renderer choice, local diagnostic recording,
  the Russian translation and clickable mobile UI, including undo and presets.
- Diagnostics uses the player directory and is opt-in. Verify the displayed switch
  and generated file on the phone, not just strings inside the APK. Compare normal
  and Galaxy paths on Mali hardware; don't infer improved FPS or heat from CI.

## Background remote sessions

The upstream 0.9.1 detached-renderer path stops redraws. Keep-alive handling in
its network thread does not replace the game packet and tick loop. Implement a
separate bounded, non-rendering tick path with an explicit opt-in; verify disconnect,
reconnect, cleanup, pause/focus and surface recreation, including pending saves.
Keep the integrated world's background-save/pause behavior unchanged by default.

The 0.9.1 integration patch extracts the existing foreground network poll and
clock/tick sequence into named helpers without changing their order. This is a
preparatory refactor only: packet and tick handlers still access UI, sound and
renderer state, so neither helper is safe to run after Android detaches its
surface. No background loop or service is enabled by this patch.

Android foreground-service eligibility, notification and lifetime must be handled
explicitly, including starting while eligible, errors and stopping when disconnected
or disabled. The existing `WorkService` is a `dataSync` service intended for sign-in
and downloads, not proof that continuous gameplay is valid on every Android version;
check current platform restrictions before reusing it. Android and vendor battery
policies may still terminate the process. Test switching apps, returning home, screen
off, disconnect, re-entry and force-stop on a real device.

## On-phone Bedrock connectivity

This is not provided by a UI option or Java keep-alive: it needs an actual on-device
Java-to-Bedrock protocol bridge, Bedrock authentication, connection and lifecycle
management. ViaBedrock and ViaProxy are GPL-3.0 and experimental. This repository's
`CONTRIBUTING.md` forbids reading or incorporating GPL source; any proposed use
requires a separate license and distribution review, not copying their source into
this project. Official product documentation can be consulted. Do not promise support
until the bridge is integrated and tested against the target servers on the phone.

A possible native building block, not a bridge, is
[`bedrock-net`](https://github.com/cinnabar-mc/bedrock-net/tree/9126e2b46a8987ad20889e535eb98850d869109d)
(MIT for Cinnabar-authored code). Its README describes NetherNet, login, resource
packs and packet I/O; it does **not** translate gameplay to Java. It requires account
credentials and the application to implement its own connection and gameplay logic.
Its pinned `protocolgen` dependency describes schemas with separate source terms,
including Mojang restrictions; audit all generated data, licenses and dependencies
before adding anything to this repository. Verify support for each target Bedrock
version and transport, including servers that need RakNet, as well as Android builds.
No code or dependencies from that project have been added.

The isolated integration also contains an experimental, bounded IPv4 RakNet UDP
offline opening exchange (`remote/bedrock/raknet.rs`). It negotiates MTU and validates
replies; it does not establish a connected session, authenticate, translate packets,
or enter a world. It is not wired into the server screen. RakNet is deprecated in
newer Bedrock versions; NetherNet is separate and remains unimplemented. Local
loopback tests cannot establish compatibility with a real Bedrock server.

## Reproducible isolated renderer integration

`tools/starling-091/prepare.sh NEW_DIRECTORY` downloads the pinned upstream archive,
checks its SHA-256, and applies the Galaxy renderer and diagnostics patch in a **new**
directory, without replacing this checkout. For an already downloaded archive, pass
its path as a second argument. Keep the new directory outside this repository.
`sunrise-migration-check.yml` prepares that source on a runner and checks the gameplay
crate, settings, UI, fallback decisions, diagnostics, shader pixel parity and an
Android compilation check. The
patch also falls back when 0.9.1's separate Mali Fast Terrain split-pass option is
active. When `sunrise-graphics.txt` is absent, the integration reads the existing
`horizon-graphics.txt` without overwriting it; a Sunrise file, even empty, takes priority.
These are integration checks, not an Android APK or a phone performance test.
The normal working branch remains on 0.9.0 until the full migration is completed.

`sunrise-091-dev-apk.yml` makes a renderer-only test APK when the workflow changes
or when manually dispatched.
It uses the separate `io.github.juanluci.starling.dev` app and a fresh runner-generated
**debug** key, not the Preview key. It does not include background play or a Bedrock
bridge. The key is not retained across runs, so a later dev APK generally cannot update
this one; uninstalling it may remove its private app data. Do not treat this as a
production upgrade or rely on it for worlds/accounts. The exported source archive has
no Git build ID, so native-mod/store build compatibility is not established.
