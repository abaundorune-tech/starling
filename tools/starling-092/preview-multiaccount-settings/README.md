# Expanded clone settings and navigation status panel
Base: exact commit 60a63debde9fcbf2e8b803aca5e7668b52ccd066, including verified manual multiaccount patch 17.
- 13 local profile settings total: existing FOV, mouse sensitivity, bobbing + touch sensitivity, virtual pointer speed, horizontal/vertical inversion, subtitles, notification duration, normal attack indicator choice, vignette, text background opacity and command suggestions.
- v1 sidecar read compatibility; v2 writes bounded values and preserves existing settings. Reset inherits the session's captured host baseline; separate mouse/touch inversion defaults preserved. Helper live touch updates do not write global controller layout.
- New Baritone/navigation status panel uses the existing per-clone navigation task and latest report. Manual refresh, session-bound stop. No new navigation starts, mining actions, server automation, or protocol modifications.
- EN/RU parity: 22 added keys, old strings unchanged. 11/11 preference unit tests + 3/3 epoch tests; forward/reverse patch check passed.
- Android type check queued separately; runtime phone/owner-controlled stand not validated. No APK built or published.
