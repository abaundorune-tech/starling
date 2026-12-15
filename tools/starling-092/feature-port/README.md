# 0.9.2 multiaccount restoration — work in progress

This directory is not yet part of the installable Preview. `apply-foundation.sh`
works on a disposable 0.9.2 tree created by `../prepare.sh`.

The port currently includes per-account renewal and profile storage, asynchronous
helper identity preparation, per-game authentication override, a non-blocking
headless scheduler primitive, a fail-closed manager for queued authorizations and
real session factories, scoped options/widget/hook-seat isolation,
resource-generation and leader-lease guards, state
translations and the local dialog implementation. The experimental port now
wires its local dialogs and commands into the disposable build; it must not be
released or used with real account data while the work remains incomplete.
The online-only and allowed-provider restrictions remain in force. The headless
factory and manager are connected to the Android event loop.
Suspending the surface closes helper sessions rather than ticking them detached.

The existing 0.9.0 multiaccount feature used the old `Game` and split-window
scheduler. In 0.9.2 the state, resources, event loop and network handling live in
separate crates and cannot be copied wholesale. The remaining work includes
auditing shared global state and completing resource-pack and lifecycle handling.
A bounded, world-only dashboard camera is now wired into the experimental build;
it and per-session follow/navigation, mirror movement, leadership transfer, window
event routing and renderer handoff remain compile-only, not verified functional or
lifecycle safety. Resource reload requests drain helper sessions and the resource
preparation worker and tracked helper network threads before resuming. DNS or
external requests can delay this without blocking the event loop. The reader, queued writer and resource-loader handles are now tracked by seat.
The registry polls completion; only explicit writer recovery/close paths join.
This does not establish teardown safety for rendering or other spawned tasks. Connection-specific server packs are
declined by helpers rather than shared across accounts. Settings remain available
only on the main account until the options UI's process-wide actions have been
isolated; this is a temporary safety restriction, not 0.9.0 feature parity.
Retiring a helper seat resets the built-in reconnect, performance overlay, and
look state before reuse. Neither reset nor reuse is allowed until all tracked workers
for that seat finish; this does not prove that other hooks or late-running asynchronous
tasks have stopped accessing that seat.

Preview upgrades retain resource-only export and use versionCodes 24–29 for
the different variants. They require the original Preview signing key and application ID.
Do not distribute an incomplete build as a completed feature. Functional tests are
not run by the dedicated build workflow, at the user's request.


## Local regression checks

From the repository root, set `tree` to a new disposable directory outside the
checkout. The first step downloads and verifies the pinned upstream tarball.

```sh
tools/starling-092/prepare.sh "$tree"
python3 tools/starling-092/resource-export/apply.py "$tree"
tools/starling-092/feature-port/apply-foundation.sh "$tree"
tools/starling-092/feature-port/test-workers.sh "$tree"
(cd "$tree" && python3 packaging/android/build_apk.py --abi arm64-v8a --profile quick --preview --check)
```

The local rustc harness uses the installed hooks and selected gameplay modules.
It tests the actual render lifecycle functions with an instrumented game and
renderer, including repeated handoffs, camera shutdown and late callbacks.
It does not log in, open a socket, render frames or test an APK. The last command
requires the Android SDK/NDK and Rust setup used by the feature-port workflow.

Before Preview: on a test device exercise a same-address reconnect while a helper
owns the surface, pause/resume during resource preparation, switch to a mirrored
helper, and request pack reload with a slow writer. Verify one responsive window,
no inherited input, no stale dashboard and no early seat reuse. Measure frame
times and memory on the Galaxy A16. No signing or release gate is changed here.
