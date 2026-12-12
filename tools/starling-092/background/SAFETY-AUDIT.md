# Detached background path: partial source audit

Scope: the isolated 0.9.2 background experiment with the foreground refactor,
service integration and per-tick guard applied. This is a source audit, not a
phone test, and does not enable or certify background play.

## Current control flow and findings

* `runtime/window_handler.rs`: the Android experiment calls `run_tick`, whose
  driver polls the remote, advances the clock, drains the pre-tick backlog and
  invokes `client_tick_steps_guarded`. The driver rechecks session identity and
  the foreground-service gate after polling and before each tick. A concurrent
  stop can occur immediately after any check: an already-started poll or tick
  is not cancelled or joined by the service gate. The experimental path obtains
  a Java-service turn token before the initial poll and holds it through the
  entire turn; this closes the stop-versus-admission race at the service lock,
  but is not yet joined with renderer/surface teardown.
* `runtime/client_tick_steps.rs`: when steps are nonzero, the guarded method
  checks the gate before `common.join_world_rest()` and again before each tick.
  A failed tick check returns without the post-loop animation update. The tick
  body runs presence, native hooks, world/client and UI-related work. It is not
  a headless-only simulation contract. These checks are not atomic with a stop
  and do not prove surface-, audio- or lifecycle-safety.
* `network/remote/raw_ingress_client.rs`: `poll_remote_events` dispatches real
  ordered packets, may wait for chunk decoding, sends suggestion requests and
  runs pending client tasks. A background poll is therefore not just a socket
  keepalive operation. It may change or close a session and invoke arbitrary
  packet/task handlers; detached-surface safety remains unaudited.
* `sunrise-client/src/net.rs::receive_play`: an unbundled Java KeepAlive is
  handled on the network thread, while completed bundles are queued for ordered
  game-thread dispatch. Existing tests demonstrate that a bundled KeepAlive
  does not receive an early network-thread response. Stopping game-thread
  dispatch is therefore not a general solution for maintaining a connection.
* `GameBackgroundService.java` / `VisibleServiceGate.java`: a visible request,
  notification checks, lifecycle invalidation and serial checks limit when the
  experiment can start. The token accounts for one native in-flight turn but
  does not wait for it at lifecycle teardown, track spawned work, cancel it or
  guarantee Android will keep the process alive.

## Remaining proof before any player-facing build

Trace and isolate packet and task handlers, game ticks, hooks, UI, renderer and
audio for the detached lifecycle; define an ownership/quiescence boundary for
stop, suspend, surface teardown, session transfer and resume; test those races
using synthetic data on a clean emulator and device. Separately review Android
foreground-service policy and design explicit consent and recovery. The current
checks do not establish those properties. Never use actual accounts or player
worlds in this experiment, and keep it out of ordinary Preview.
