# Quarry Preview 41 Java server compatibility

The multiplayer menu allows manual selection of Java 26.4 (beta),
26.3 (native), 26.2, 26.1–26.1.2, 1.21.11, 1.21.9–1.21.10, and 1.21.7–1.21.8. Other
releases are not advertised. The build tests login, chunk decode and
server-confirmed movement against the official vanilla server on loopback
before building and signing the Android APK. This does not qualify every
inventory, chat, mod, entity, resource-pack or online authentication case.

The APK retains the Preview package and signing certificate for upgrades
from compatible Preview installs. Version code is 41.
The signed APK is a GitHub Actions artifact. No GitHub Release is published.

## Entity metadata

Apply layer 13 after the visual registry changes from Preview 39. On network servers,
an already decoded field outside a known entity's layout is dropped before
updating gameplay and labels. The first occurrence per process logs only
the layout name, index, serializer and field count. Unknown entity types
keep their extension fields. A wrong type for a known field still fails.
The wire decoder, world state checks and handling of absent entities are
unchanged. Local worlds and offline replays keep strict index checks.

To run the regression tests from the prepared source tree, use
`cargo test --locked -p sunrise-client-gameplay --lib --features sunrise-protocol/protocol-778-dev starling_metadata_tests`.

## Java 772

Layer 14 adds protocol 772 (1.21.7 and 1.21.8) using Horizon's MIT packet and
registry tables. It handles legacy short velocities, absolute player rotation,
spawn position with the current connection's dimension, old explosion headers,
player metadata ordering, and the historical NBT shoulder serializer.
The full CI workflow requires both releases to join, decode chunks, bind visual
registries and have motion saved by their vanilla loopback server before signing.
This remains experimental. External servers, online authentication, modded
registries, all inventory/UI paths, and Android runtime require further testing.
26.4.1 protocol 779 is not advertised: it is not the 778 transport.
