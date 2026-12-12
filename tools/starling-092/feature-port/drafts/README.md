# Unapplied UI port draft

These files are a starting point, not integrated or compile-checked, and must not
be shipped as a working feature. `multiaccount-ui.rs` combines the previously
ported state with a mechanical adaptation of the old account dialogs. The two
patches sketch per-client storage and local-only dialog routing; the chat parser
is another draft dependency. They are not applied by `../apply-foundation.sh`.

Before enabling this code, adapt it to 0.9.2's split game/client state, resolve
all platform gates and API/type differences, and connect real per-account game
sessions, lifecycle, command handling, movement and renderer handoff. Local
account actions must only be accepted from a locally created dialog, including
after close/reopen or connection replacement. Do not expose the controls until
there is a command consumer and safe account/session ownership.
