# Preview42 legacy compatibility checkpoint (not yet an APK)

Apply 16-java-771.patch only after exactly the Preview42 source layers from fork commit a5028639c652aa9e528b0bcbedee2ccc6ede5386. Verify patches.sha256, then git apply --check and git apply to the prepared source tree. Does not change package, version code, MD3, signer, account or authentication settings. Adds actual 1.21.6 option (protocol 771), uses reviewed 772 packet layout and the distinct 771 exact MIT Horizon table for item and sound IDs; no 763 admission.

Validated locally, Rust 1.99.1:
* 9/9 actual Cargo tests (771 and 772), 1415 item and 1727 sound ID inverse checks, shared 27946 block states.
* Official vanilla 1.21.6 loopback: Sunrise protocol example logged in, configured, decoded native chunk, and server persisted movement.
* Full sunrise-client-lib local_visual_session compiled and ran against same official version: visual registry binding, configuration complete, world, decoded chunk, ordinary motion; server persisted X=-8.1. User accepted Minecraft EULA for these isolated tests. Server stopped. No public server/online authentication or Android device test; no APK build or release started.

1.20.1 (763) remains a separate test-only prototype: legacy direct Play, 145 registry entries and normal player movement proved on the owner's local server. Older versions are NOT advertised yet.
