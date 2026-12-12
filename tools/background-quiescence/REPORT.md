# Phase report: background quiescence experiment

Scope: standalone synthetic Rust code only. The 0.9.2 game, Preview and Android
service were not modified. This is not a working background-play feature.

1. **Study and plan.** Reviewed the existing gate, service, pacer and safety
   audit. The risk selected was a stop racing an already-admitted turn. The
   existing structural guard check passed; the preceding Android experiment
   [CI run](https://github.com/abaundorune-tech/starling/actions/runs/48945385215)
   was green, but does not test this new standalone gate.
2. **Basic implementation.** Implemented an isolated mutex-protected gate with
   admission, epoch, nonblocking revoke and a guard representing in-flight work.
   After an initial CI startup failure, changed checkout to the repository's
   existing convention; [baseline test passed](https://github.com/abaundorune-tech/starling/actions/runs/48946627030).
3. **Tests.** Added revoke/drain, transfer, panic-unwind and a coordinated worker
   test. A test compilation run failed; adjusted worker channel ownership and
   [re-ran successfully](https://github.com/abaundorune-tech/starling/actions/runs/48946762100).
4. **Refactor.** Centralized poison handling for admission and query methods;
   [tests passed](https://github.com/abaundorune-tech/starling/actions/runs/48946823084).
5. **Edges.** Checked overflow, leaked guard, poison, competing admissions and
   stale tickets. Review found that epoch and serial alone could collide across
   gate instances; tickets now retain gate identity.
   [Tests passed](https://github.com/abaundorune-tech/starling/actions/runs/48946978923).
6. **Documentation and example.** Documented ownership and failure limitations;
   CI compiles and runs the synthetic example. A workflow edit was corrected
   before the successful [documentation check](https://github.com/abaundorune-tech/starling/actions/runs/48947069547).
7. **Alternative.** Implemented a sequential-owner state model and documented its
   tradeoffs against mutex plus guard. A bounded comparison checks 32,768 traces
   of five commands, for a single owner. The model is not an actor queue or a
   concurrent model checker. [Comparison CI](https://github.com/abaundorune-tech/starling/actions/runs/48947228419)
   reported `10 passed; 0 failed` for the gate and `3 passed; 0 failed` for the
   alternative model; the example also ran. These counts are tests, not coverage
   percentages or performance measurements.
8. **Final review.** Reviewed contracts, edge cases, documentation and isolation;
   final CI on this report revision is the authoritative validation of these
   files. See the workflow `Background quiescence standalone experiment`.

## Remaining work and risks

No integration with actual session ownership, packet handling, ticks, surface,
UI, audio, service lifecycle or Android exists. Revocation does not cancel work;
quiescence is a snapshot, and a leaked/early-dropped guard or untracked spawned
work needs explicit handling. The actor model omits its queue, gate-bound ticket
identity, backpressure and error recovery. Neither option is benchmarked or
proven safe for gameplay. A future integration must establish lifecycle ownership,
wait asynchronously without blocking the main thread, trace all relevant work,
and test with synthetic data on an emulator and a device before any player use.
