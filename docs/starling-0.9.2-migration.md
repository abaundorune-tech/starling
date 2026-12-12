# Starling 0.9.2 integration

The working branch remains based on the 0.9.0 checkout. This integration prepares
an **isolated** copy of upstream Starling v0.9.2, commit
`4dd63858a1eba1ab8d52d0f5d8912eeff2ea14ef`, using its pinned archive SHA-256.
It does not merge upstream into this checkout.

`tools/starling-092/prepare.sh NEW_DIRECTORY [ARCHIVE]` applies the Galaxy A16
renderer/diagnostics changes, the unfinished offline RakNet opener and the
foreground tick refactor. The 0.9.1 patch files are copied into this directory
so changes to the older integration cannot silently alter a 0.9.2 build. The
renderer patch applies to the 0.9.2 source with no fuzz; compilation and tests
are still required. New upstream fixes include refresh-rate behavior and small
GPU limits, but their interaction with Galaxy A16 must be checked on the phone.

The `sunrise-092-check.yml` workflow checks the integration, including software
GPU tests and Android arm64 compilation. The separately triggered
`sunrise-092-preview.yml` produces a Preview upgrade only if the old 0.9.1
Preview APK's certificate matches and its version code increases from 15 to 16;
the normal release app has a different package/signature. Back up user data and
verify before installing. Build/test results are not evidence of improved FPS
or reduced heat on a real Galaxy A16.

Bedrock login/translation and background play are **not implemented in this
Preview**. The offline RakNet opener is not a working Bedrock session. An
experimental, explicitly opt-in background loop can be prepared independently
with `prepare-background-experiment.sh`; it is excluded from the Preview build,
is not safe for player data and has not passed on-device/server testing. See
`tools/starling-092/background/README.md`.
