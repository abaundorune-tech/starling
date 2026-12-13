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
external requests can delay this without blocking the event loop. This still does
not establish teardown safety for writer, rendering, or other spawned tasks. Connection-specific server packs are
declined by helpers rather than shared across accounts. Settings remain available
only on the main account until the options UI's process-wide actions have been
isolated; this is a temporary safety restriction, not 0.9.0 feature parity.
Retiring a helper seat resets the built-in reconnect, performance overlay, and
look state before reuse. A seat is not reassigned until its tracked network
readers finish; this does not prove that other hooks or late-running asynchronous
tasks have stopped accessing that seat.

A future Preview must retain the resource-only export, use a versionCode greater
than 17, match the existing Preview signing key, and retain its application ID.
Do not distribute an incomplete build as a completed feature. Functional tests are
not run by the dedicated build workflow, at the user's request.
