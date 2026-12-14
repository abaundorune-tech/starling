# Starling Preview 23: Clone Chorus (experimental)

Enable Earshot, restart, and join a Simple Voice Chat server that allows recording.
Start your clones on that same server. On the original account, open Earshot →
Soundpad → Clone chorus. Wait for the ready count.

- Off by default and not saved. Repeats only the original account's transmitted
  microphone phrases and Soundpad clips (including Online), up to 15 seconds each.
  Mic phrases end after a pause/release; Soundpad clips finish before the first repeat.
- Up to six ready clones take turns with a 700 ms gap after the original and
  after each clone finishes. New rounds are not queued while one is already active.
  New clones are not added to a round after it starts.
- Clones use separate SVC sessions and their own proximity positions. They do
  not open a microphone or speaker. The original account can send Soundpad while muted.
- Group chat, whispers, server recording restrictions, other servers and lost
  voice sessions are not replayed. Each voice socket must match the original
  account's voice server address as well as the Minecraft server address.
- Tap the chorus button again or tap Stop in Soundpad to turn it off and clear
  the round. The round also stops on original logout, session/routing change, or
  a pause in game ticks. Audio is held temporarily in RAM only; no files or
  server-side changes. Disconnected clones are skipped.
- Device/server validation remains required. Use a test server and listen from
  another player to verify voice identity, order, range and stopping.
