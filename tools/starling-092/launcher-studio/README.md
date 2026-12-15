# Starling Studio launcher overlay

Apply after the experimental Preview 26 overlay. The launcher retains the
installed package, persisted theme and available actions. A fresh theme
defaults to Emerald Forest. The Play home, account header, navigation,
progress view, Settings and Wardrobe adapt to compact screens.

Motion is time-based and disables under the launcher/system settings.
The Rust launcher requests frames for visible changes, rather than continuously
rendering when idle. Short input bursts are coalesced, and launcher animation
uses the existing rendering pass. This does not change the separate first-run
game preparer or in-game renderer.

Use [device-checks.md](device-checks.md) to compare frame presentation, touch,
controller and reduce-motion behavior on a phone.
