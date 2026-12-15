# Standalone background quiescence experiment

This dependency-free Rust experiment explores one specific prerequisite for
background work: close admission for an epoch and determine whether its single
admitted turn has returned. **It is not integrated into the game or Android
service, does not make detached ticks safe, and must not be shipped to players.**
No account, game data, networking or server is used in the example or tests.

## Contract

A lifecycle owner creates a `Gate`, calls `open(nonzero_serial)` and distributes
its opaque ticket to a worker. `begin(&ticket)` atomically verifies the exact
gate and epoch and permits at most one `Turn`. The worker holds that guard for
**all** relevant work and drops it only after the work really ends. Revoking the
current ticket atomically stops new admissions and returns whether no work was
in flight at that instant. `quiescent()` observes a closed gate and no guard.
An owner can open a fresh epoch only after the previous guard has gone away.
A stale ticket cannot begin or revoke a new epoch, even for the same serial or
on a different gate. Exhausted epochs and poisoned mutexes fail closed.

`example.rs` shows a synthetic serial and revoke-before-drop; compile and run:

```sh
rustc --edition 2021 --crate-type lib --crate-name turn_gate \
  tools/background-quiescence/turn_gate.rs -o /tmp/libturn_gate.rlib
rustc --edition 2021 tools/background-quiescence/example.rs \
  --extern turn_gate=/tmp/libturn_gate.rlib -o /tmp/turn-gate-example
/tmp/turn-gate-example
rustc --edition 2021 --test tools/background-quiescence/turn_gate.rs -o /tmp/turn-gate-tests
/tmp/turn-gate-tests
```

## Limits and integration obligations

* Revocation **does not cancel** a running operation; the owner must not destroy
  resources until all relevant work is known to have ended. Never wait on the
  Android main thread: a synchronous wait can deadlock UI-dependent work.
* `quiescent()` is a snapshot, not a permanent promise: the sole lifecycle owner
  must coordinate reopening with teardown and must not reopen a stopped session
  from a delayed request. Ticket validity is not server identity or consent.
* A guard must cover all spawned/asynchronous work that can touch the resource;
  dropping it early makes the answer meaningless. A leaked guard keeps the gate
  busy indefinitely. Panic-unwind drops a guard, but abort, process death and
  tasks outside the guard have no quiescence guarantee.
* This does not audit packet handlers, ticks, rendering, UI, audio or mods, and
  it does not prove Android lifecycle or foreground-service policy compliance.
  Integrating it would require a separate design, instrumentation and tests on
  a clean emulator/device; ordinary Preview remains unchanged.

## Alternative: a serialized owner

`actor_model.rs` is an executable **state model**, not an Android actor or a
queue. An owner could serialize Open/Begin/Revoke/Finish messages instead of
sharing a mutex. Its tests check ordered commands, stale completions, and 32,768
bounded command traces against the mutex gate for one owner. This is not a
concurrent model checker and does not cover Android or process failure.

| Concern | Mutex + RAII guard (prototype) | Serialized-owner model (alternative) |
|---|---|---|
| Admission and revoke | Same mutex orders both immediately | Ordered only once the owner processes commands |
| End of work | Guard drop records completion | Worker must send a matching Finish; owner must remain alive |
| Shutdown | Observe closed + no guard; no blocking wait provided | Revoke acknowledgement and later Finish/query required |
| Failure | Poison or lost guard fails closed | Lost Finish/owner or full queue needs an explicit failure policy |
| Integration | Requires every relevant operation to hold the guard | Requires an owned queue, routing, backpressure and lifecycle acknowledgements |

Neither option cancels work or proves detached-surface safety. The actor model
is intentionally incomplete: it does not implement transport, acknowledgements,
backpressure, gate-bound ticket identities or actual asynchronous work. There is
no benchmark; neither approach is claimed faster or safer in the real game.

See [REPORT.md](REPORT.md) for the phase-by-phase checks and open risks.
