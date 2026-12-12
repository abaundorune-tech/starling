# Android background tick experiment — not a player build

This adds an **isolated, compile-time opt-in experiment** for a connected remote
session to the separately prepared 0.9.2 tree. Normal `prepare.sh`, Preview and
development APK workflows do not apply it. No player APK should be built or
published from this code.

On Android, after the surface detaches, the experiment wakes at roughly 50 ms,
polls the remote connection, then advances the existing game tick path. It stops
ticking if the session is not ready, when joining/reconfiguring/disconnecting,
while saving, in integrated worlds, or during scripted runs. It clamps elapsed
time to 250 ms per wake and drops longer gaps rather than replaying a long
backlog. The scheduler starts a fresh interval when the session changes, when
eligibility is lost, and across suspend/resume; it never reuses elapsed time
from the previous session. These are initial safety gates, not evidence of safe
background play.

**Unresolved blockers:** the existing poll and tick path can invoke UI, audio,
mods and renderer code; those calls have not been audited against a detached
surface. The serial and service gates are checked again after both the initial poll and
the pre-tick backlog drain, which can itself disconnect or replace a session.
The same session and service checks are repeated before world-rest preparation
and before each tick within a catch-up batch; remaining ticks and the post-loop
animation update are skipped if a gate closes. Synthetic tests cover transitions
in the pacing driver, and a structural check covers the placement of these guards, but no real transfer has been tested. An experimental Android 14+ `specialUse` foreground service is started
only while the game is visible, requires notifications, and offers a stop action.
A main-thread lifecycle gate cancels a queued start if the activity pauses or
the session is released. The tick loop requires confirmation that promotion
succeeded and that app and channel notifications remain enabled; a stopped/refused
service disables background ticks. The experimental game path now obtains an
opaque, single-turn admission from the Java service before polling and releases
it after the entire poll/prepare/tick turn, including error returns. Admission and
service STOP/release share a lock; a stopped service cannot admit a new turn, and
a new session cannot admit one while the previous token remains outstanding.
STOP does not interrupt the admitted turn, and this is not a surface-teardown
barrier. JNI cleanup failure leaves the token outstanding and fails future
admission closed. These mechanics do not establish detached-surface safety. It has no player-facing opt-in UI or wake lock,
and Android may still suspend or kill the process. Suitability of `specialUse` for
distribution requires policy review. No account, Bedrock bridge or real multiplayer
server behavior is covered by the tests. Do not test with player worlds/accounts or
distribute this experiment.

`prepare-background-experiment.sh NEW_DIRECTORY` prepares an isolated source
tree and applies this extra patch. The path is inert unless compiled with
`STARLING_EXPERIMENTAL_BACKGROUND_TICKS=1`; do not use that variable with a
player build. CI only compiles the experimental Android code and tests the pure
pacer and the same poll/guard/tick dispatch through a synthetic localhost socket.
A separate synthetic APK exercises the service lifecycle and turn-admission
stop/restart handling on an Android emulator; it contains no game, network,
account or player data. The actual game JNI/turn path is typechecked but not
executed by that APK. Neither test establishes
Minecraft server compatibility or verifies the game on a phone. CI does not
build or distribute a player APK.

See [SAFETY-AUDIT.md](SAFETY-AUDIT.md) for the current partial call-path audit
and the remaining stop/surface/session proof obligations.
