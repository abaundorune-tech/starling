# Starling Preview 28 (experimental)

The overlay applies to the prepared Preview 27 tree. It preserves the Preview
Android application ID and existing signing workflow, and raises the version
code to 28. It does not enable the separate detached-tick experiment.

* A cold start goes to the launcher. **Play** requests an internal one-shot
  handoff; old direct-open preferences cannot launch the game. Android can
  still bring an already-running game task back to the screen.
* To retain a live session while switching apps, enable the option under
  **Settings → Launcher**, allow notifications, then use Home or minimize.
  The notification lets the player resume or stop it. Removing the task or
  force-stopping the application does not restart the session. Rendering,
  transient Soundpad playback and microphone capture are paused offscreen.
  The game does not simulate offscreen; server connection retention is best
  effort. There is no wake lock or exemption from battery restrictions.
* Soundpad has separate clips/queue, online effects, music search, and web view.
  The game language controls Soundpad and native search localization.
  Music uses actual public-domain/CC0 MP3 recordings from Wikimedia Commons,
  not a commercial streaming catalog. Search only lists results. An explicit
  selection sends audio through an active in-game voice connection. The Web
  tab plays locally, not through the game.
* The build is experimental. See `ANDROID-QA.md` for install, lifecycle,
  localization and actual device checks.

References: [Android foreground service types](https://developer.android.com/develop/background-work/services/fgs/service-types),
[MediaWiki Search API](https://www.mediawiki.org/wiki/API:Search),
[MediaWiki Imageinfo API](https://www.mediawiki.org/wiki/API:Imageinfo).
