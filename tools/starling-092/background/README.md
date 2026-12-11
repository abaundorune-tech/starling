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
surface. The session serial gate has a unit test but has not been tested with a real
transfer. No Android
foreground service, notification, wake lock or operating-system lifetime
policy is implemented; Android may suspend or kill the process. No account,
Bedrock bridge or multiplayer server behavior is covered by the pacer tests.
Do not test with player worlds/accounts or distribute this experiment.

`prepare-background-experiment.sh NEW_DIRECTORY` prepares an isolated source
tree and applies this extra patch. The path is inert unless compiled with
`STARLING_EXPERIMENTAL_BACKGROUND_TICKS=1`; do not use that variable with a
player build. CI only compiles the experimental Android code and tests the pure
pacer and the same poll/guard/tick dispatch through a synthetic localhost socket.
The socket test checks disconnect, replacement, reconfiguration and error paths;
it is not a Minecraft server or an Android lifecycle test. CI does not build or
distribute an APK or demonstrate phone behavior.
