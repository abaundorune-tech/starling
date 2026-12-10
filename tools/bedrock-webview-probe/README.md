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
protocol. CI runs on desktop Chrome, not Android WebView. Android WebView support,
app lifecycle, background behavior, WebView provider version, integration policy,
security and notices require separate review and real-device tests. Calling a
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
