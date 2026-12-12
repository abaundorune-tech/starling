# Platform WebRTC feasibility probe

A standalone page with no third-party JavaScript, build dependencies, external
STUN/TURN or real credentials. Two `RTCPeerConnection`s in the same page
exchange two ordered binary messages. It is a browser API experiment, not a
NetherNet implementation, Minecraft client, server-authentication mechanism,
or native bridge. It is **not included in the APK**.

Open `index.html` in a browser and press the button. The browser may gather host
ICE candidates and send locally routed UDP traffic; no external signaling or
ICE servers are configured. This does not prove there are no host-network or
privacy implications on every implementation. Do not use real SDP or tokens.

`test-chrome.mjs` runs the same test with an installed Chrome over the DevTools
protocol. A separate workflow also exercises the UI in an Android emulator.
App lifecycle, background behavior, other WebView versions, integration policy,
security and notices require separate review and further real-device tests. Calling a
platform API is not a waiver of the project's source/license requirements and
does not clear the blocked Rust experiments. No user data is sent.

Desktop Chrome CI run `48529193738` passed the local two-message probe. This
is only a desktop browser result, not a result on the user's Android device or
proof of interoperability with NetherNet.

## Separate Android diagnostic

`android/` builds a separate app (`io.github.juanluci.starling.webviewprobe`),
not Starling, Preview, or Dev. It loads only the bundled test page into the
system WebView, displays the WebView provider/version, and runs the same local
probe when the button is pressed. The diagnostic requests Internet permission
for WebRTC host candidates, but has no account, server or native bridge. It
blocks WebView resource requests and navigation and uses no external ICE server.
It is foreground-only; background use is not tested. A passing local test does
not establish Bedrock compatibility or security of a future native bridge.

The APK workflow uses an ephemeral 30-day debug signing key; it does not update
Starling. Future diagnostic APKs may have a different signature and require
uninstalling the old diagnostic before installing. Never use this test key for
production or copy it to the repository.

Android emulator CI `48532055103` passed: x86_64 Android 35, Google WebView
124.0.6367.219. The emulator installed and exercised an APK built separately
from the same source commit; it is not a test of a physical Samsung device.
An independently built artifact from commit `82531c7216ac6d056b03da20288b1ceb1d8946ff`
was signature and archive checked in CI `48532516424`. The artifact is a
diagnostic only and is not linked into the game.

A user-provided screenshot from a previously reported Samsung Galaxy A16 4G
shows the local diagnostic succeeding with `com.google.android.webview`
158.0.8127.92: two ordered messages, nine bytes. This is a user-reported
foreground result for this one device and WebView version; the screenshot
does not independently identify the installed APK checksum. It is not a test
of a remote peer, Bedrock server, login, background execution, or the game.

## Synthetic NetherNet-style frames

The second button opens the documented `ReliableDataChannel` (ordered,
reliable) and `UnreliableDataChannel` (unordered, maxRetransmits 0) between
two local WebRTC objects. It sends a 400-byte synthetic message in four
countdown-prefixed reliable fragments and one small unreliable message. A
128-byte SCTP frame limit is deliberately imposed for this test; it is not a
claim about the device's negotiated maximum. No credentials or server are used.

The standalone `framing.js` is based on the public
[NetherNet onboarding format](https://mojang.github.io/bedrock-protocol-docs/guides/nether-net-onboarding-guide/),
not an implementation copied from another project. It bounds frame size,
assembled message size and fragment lifetime, rejects malformed countdowns,
and poisons the receiver after errors. `checkTimeout()` must be scheduled by a
future owner even if traffic stops. Its hard limits are conservative experiment
limits, not protocol guarantees. `node test-framing.cjs` checks normal and
error cases without any Rust dependencies.

This does **not** implement HTTP/LAN signaling, `a=identity`, server trust,
Bedrock packets, real peers, gameplay or a native bridge. The browser exchanges
in-memory SDP between its own two objects. A successful synthetic test does not
validate a NetherNet server or authorize sending tokens. The earlier Rust
license gate remains blocked and is not bypassed by this prototype.

## Isolated peers and mock signaling

`cross-process/test.mjs` launches two separate local Chrome processes, each with
its own profile and peer. A short-lived Node HTTP test service binds only to
`127.0.0.1`. It simulates GET `/v1/join` and a single POST
`/v1/join/local-test-client` containing a complete SDP offer and answer, without
logging the SDP or candidates. It rejects authorization/cookies, oversized SDP,
and non-test routes. The metadata JSON is synthetic, not an interoperability
fixture. The caller is the test harness, not an Android app or a general-purpose
HTTP client. Full ICE uses host candidates only and no external STUN/TURN.

The test verifies two channels, fragmentation, and an echo in both directions
across process isolation.
The mock includes a synthetic identity fixture and prearranged test pin, but
HTTP is **not authenticated** and is not secure for real traffic. This mock must never listen on a network
interface or be used with a real server, SDP from untrusted users, or tokens.
It does not validate cross-device networking, internet traversal, Android
lifecycle, login, or production NetherNet compatibility.

CI run `48558172313` passed the bidirectional isolated-peer test in desktop
Chrome with the local mock service. This result does not imply Android,
cross-device, or real-server interoperability.

### Detached fingerprint proof experiment

The test harness now generates an ephemeral P-384 key and adds a **test-only HTTP
header**, not a NetherNet `a=identity`, containing an ES384 detached signature
over the synthetic answer's SDP fingerprints. The caller checks the proof with
the test key supplied out of band before giving the answer to the peer. A
separate test covers changed fingerprints, keys, signatures, malformed encodings,
unsupported headers and algorithms; Node crypto and WebCrypto cross-check the
signature representation. No real tokens, keys, or untrusted inputs are used.

`cross-process/fingerprint-proof.mjs` deliberately accepts only a narrow set of
SDP and JWS forms. It is **not** a general SDP/JWT parser, an implementation of
NetherNet identity, or a production authentication API. It does not validate
JWT issuer, expiration, account identity, TLS, TOFU, or the signaling route. A
valid signature proves only possession of the test key and binding to the
extracted fingerprint bytes; it does not authenticate a real server. Never use
this experiment to approve a peer, send credentials, or join a game.

### Synthetic operator assertion

A separate Node-only lab generates a disposable P-384 operator key, constructs
a narrow `a=identity` fixture containing a self-signed JWT and detached
fingerprint proof, and verifies it against a pin passed out of band by the test
harness. Only after those checks does the harness strip the test attribute and
pass the answer to WebRTC. Negative cases include a changed fingerprint, wrong
pin, bad signatures, missing/duplicate attributes, malformed encodings and
expired synthetic tokens. This uses only test keys, no real account tokens.

`synthetic-identity.mjs` intentionally accepts only its own fixture shapes,
rejects many legitimate forms, imposes lab-specific lifetimes and is **not** a
production parser, JWT validator, TOFU store or security approval. The test pin
is generated in the same process, so it is not evidence of server trust.
There is no TLS verification, user approval flow, real issuer validation or
account authorization. Never use these functions for a real connection.

### Isolated Android message-port probe

The diagnostic app's third button checks a **one-shot**, fixed-payload path
from a local WebRTC peer through a second peer, Android via `WebMessagePort`,
and back through WebRTC. The app transfers
a port only to its exact synthetic local HTTPS origin, refuses page navigation
and external WebView resources, and exposes no `addJavascriptInterface` object.
The native side accepts exactly one known 512-byte synthetic value in canonical
base64, rejects all other messages and transferred ports, and closes the port on
activity destruction. This is deliberately **not** a general native bridge, a
credential API, a game integration or a background service. It is not included
in Starling. Navigation/origin enforcement, WebView implementation behavior,
lifecycle, error handling, performance and an independently reviewed security
design remain necessary before any production use. No real user data is sent.

The synthetic WebRTC → Android port → WebRTC round trip passed on the Android
35 x86_64 emulator in CI run `48582570629`. The separate host-JDK validator
accepted the fixed payload and rejected malformed/modified inputs in run
`48582570657`. These tests have not been run on the user's phone and do not
exercise authentication, a real server, production lifecycle, or the game.

### Synthetic two-WebView relay experiment

`android-two-peers/` builds a separate, CI-only test app with two independent
WebView instances and two local WebRTC peers. An in-memory, one-shot Java relay
moves a full offer and answer over two origin-scoped `WebMessagePort`s; the
peers exchange and echo four framed reliable fragments (400 bytes) plus one
small unreliable message. The relay rejects invalid order, duplicates, extra
ports and oversized signaling; pausing or destroying the activity closes the
ports and WebViews. No real credentials, server, TLS, STUN/TURN, game packets,
or persistent storage are involved. SDP and candidates are not logged.

The peers run on the same device and may share a WebView renderer process;
this is not a two-device or process-isolation test. Android and WebRTC may
still gather local host candidates. The relay intentionally does **not** parse
SDP, verify identity, implement NetherNet signaling or establish trust. It is
not a reusable bridge and is not included in Preview. This cannot authorize a
real server connection; security, trust, lifecycle and licensing remain open.

The two-WebView experiment now also constructs a **synthetic** ES384 operator
assertion in the answering WebView and verifies its self-signed JWT, detached
fingerprint proof, timestamp and explicitly supplied test-key pin in the other
WebView before calling `setRemoteDescription`. The pin is transferred by the
same local test harness, so it is *not* independent server authentication. Bad
pins, tampered fingerprints, missing assertions and expired fixtures must be
rejected. A Node-crypto implementation cross-checks WebCrypto signatures in
both directions. These intentionally narrow fixture parsers reject legitimate
variants and must not be reused for production trust or real keys.

On the same synthetic connection, the answering WebView passes five known binary
frames to Android through its port, receives them back, and then echoes them via
WebRTC. The native validator permits only the fixed test pattern and fails
closed on wrong order, duplicates and size/encoding errors. This is not a game
transport, JNI bridge, generic packet API, real signaling endpoint or Bedrock
login. All keys, SDP and data are ephemeral and test-only.

The Android CI-only app also exercises `GET /v1/join` and a single `POST` of
synthetic SDP through a native HTTP client and server bound to 127.0.0.1. The
server accepts only a fixed test route, rejects credentials and enforces size
bounds. Cleartext HTTP is enabled **only in this isolated diagnostic** for the
loopback mock; it must not be copied into the game. There is no real endpoint,
TLS, user authentication, or interoperability claim.

After the synthetic identity and frame checks, the initiator sends a real
wire-shaped (but test-only) Bedrock protocol 2225 `RequestNetworkSettings`
batch through the reliable channel. The answering WebView forwards it to a
fixed native fixture, which rejects anything except that exact request and
returns a synthetic `NetworkSettings` batch. The initiating Rust session parses the returned frame, and an independent
bounded codec has version-rejection and malformed-input tests. This establishes a mock transport-to-codec path only: there is no
actual Bedrock server, Login, encryption, active compression, packet translation,
or proof that protocol 2225 applies to the user's chosen server.

The CI-only Android test now links the dependency-free Rust framing codec into
the x86_64 emulator app through a bounded C/JNI shim. For each of the five
fixed native-echo frames, Android compares the WebView frame against Rust's
encoded fixture before sending the echo. The shim has a deliberately tiny
input cap and is not a production bridge or a player-data interface. The game
and Preview remain unchanged; a test-only ARM64 library is linked and checked
separately, but not exercised by this x86_64 emulator build.
The native fixture additionally uses the existing dependency-free Rust Bedrock
settings encoder/parser via JNI to check the synthetic request and response.
That direct compilation does not include the blocked RakNet dependency graph;
it also does not establish license clearance for unrelated transports.

Full ICE gathering in the Android emulator has intermittently stalled before
any offer was produced (for example CI 48836528604). The probe now times out
rather than waiting indefinitely; it does not fall back to incomplete SDP or
claim those runs passed. This remains an unresolved runtime reliability issue.

In the CI fixture the outgoing RequestNetworkSettings frame now originates in
an in-memory Rust session, passes through JNI and the initiating WebView's
reliable channel to the second WebView, and the mock settings reply returns to
the same Rust session. Local-admission ordering, malformed replies, bounded
handles and teardown are checked. Handles and data are test-only; this still
is not connected to the game and "verified" means only a synthetic fixture.

The same test-only Rust handle now continues beyond synthetic settings into an
unencrypted/uncompressed batch: it queues a fixed harmless packet, sends its
NetherNet frame through both WebViews, and decodes a larger synthetic response
in the same Rust session. The exact received WebRTC frames pass through JNI;
Rust reassembles their two fragments and validates the fixed 200-byte packet.
This is a synthetic exchange, not a game packet or Login, and
compressed/encrypted sessions remain unsupported by this test path.


**Wire-format correction:** earlier test sessions used the RakNet-only `0xFE`
marker inside NetherNet data messages. Those sessions verified only agreement
between our own fixtures and were not wire-compatible evidence. The current
fixture omits that marker before and after settings; RakNet's separate codec
retains it. This follows the documented transport distinction in
[Bedrock protocol](https://minecraft.wiki/w/Bedrock_Edition_protocol#Packet_Format).
No real-server or version interoperability claim is made by this correction.
