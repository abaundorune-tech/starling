# 0.9.2 multiaccount restoration — work in progress

This directory is not yet part of the installable Preview. `apply-foundation.sh`
works on a disposable 0.9.2 tree created by `../prepare.sh`.

The port currently includes per-account renewal and profile storage, asynchronous
helper identity preparation, per-game authentication override, a non-blocking
headless scheduler primitive, a fail-closed manager for queued authorizations and
real session factories, scoped options/widget/hook-seat isolation,
resource-generation and leader-lease guards, state
translations and the local dialog implementation. The dialogs are included in
the compile-only port but not reachable until session management is ready; clicks must remain
local-only. The online-only and allowed-provider restrictions remain in force.
The headless factory and manager are connected to the Android event loop, but
their UI is intentionally unreachable until the remaining work is complete.
Suspending the surface closes helper sessions rather than ticking them detached.

The existing 0.9.0 multiaccount feature used the old `Game` and split-window
scheduler. In 0.9.2 the state, resources, event loop and network handling live in
separate crates and cannot be copied wholesale. The remaining work includes
connecting the controls, auditing shared global state, and completing
resource-pack handling and renderer handoff. The per-session follow/navigation
and mirror-movement ports are still under compile-only integration; the renderer
preparation and rollback primitive is not yet connected to event routing.

A future Preview must retain the resource-only export, use a versionCode greater
than 17, match the existing Preview signing key, and retain its application ID.
Do not distribute an incomplete build as a completed feature. Functional tests are
not run by the dedicated build workflow, at the user's request.
