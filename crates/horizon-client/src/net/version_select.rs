//! Which Java release the client asks to speak, and what a server's answer means for that request.
//!
//! The archived Preview 38 patch set (`tools/starling-092/preview-java-versions/`) offered a
//! release to pick and then spoke it whatever the server said. This module is the portable part of
//! that capability, restated for this tree: the request is read here, checked against the one
//! protocol table [`ServerVersion`] holds, and combined with what the server reports into **a
//! single [`Verdict`]** that the server list reads as "offer it?" and the network thread reads as
//! "speak what?". Two callers, one function, so the list can no longer show a server as joinable
//! that the join refuses, or the other way round.
//!
//! The release names come from the protocol table, so a row of the menu and a value of the
//! environment are two spellings of one request: [`menu`] builds the rows, [`classify`] reads both,
//! and [`verdict`] answers for both. The row labels and notes are the user-facing part, and belong
//! to the screen that draws them.
//!
//! # Selecting a release
//!
//! The multiplayer menu's Server Version page selects a row ([`set_chosen`]), and so does
//! `HORIZON_SERVER_VERSION`, which names a release (`26.2`, `1.21.8`) or a protocol number (`776`);
//! `native` speaks this build's own protocol and forbids negotiating for another, `auto` asks for
//! the rule that existed before selections. Case and surrounding spaces do not matter, and every
//! release that shares a protocol selects the same translation, so `26.1.1` and `26.1.2` are the
//! same answer. Selecting a release is consent to translate for it, which is why it works without
//! `HORIZON_OLDER_SERVERS`: that switch gates the *automatic* rule only.
//!
//! A stored choice wins over the variable while it stands, and [`clear_chosen`] hands the decision
//! back to it (the page's Reset). The choice is held in `CHOSEN` behind a lock and is never
//! written to the environment: the render thread would be changing what every other thread reads,
//! which is a data race rather than a setting.
//!
//! It is saved as a setting in its own right: [`SETTING`] is a line of the file the platform's
//! stores share (`horizon_hooks::settings`), read and written by the engine as it loads and saves
//! the player's settings, so the
//! choice survives the game without anything in this module touching a file or a thread's
//! environment. A line that the one rule refuses is dropped as unreadable, and the value it names
//! is never offered as a row.
//!
//! # No silent anything
//!
//! A request that cannot be honoured stops the connection with a reason the user can act on
//! ([`Denial::reason`]) instead of quietly speaking something else:
//!
//! * a release this build cannot translate (26.4, protocol 778) is refused outright;
//! * a release the server contradicts (`native` against a 26.2 server, a `26.2` selection against
//!   a 26.3 one) is refused as a mismatch, because proceeding would translate for a protocol the
//!   server does not speak;
//! * anything the request does not resolve to is refused, not guessed at.
//!
//! With nothing selected, [`verdict`] keeps the behaviour this tree already has: the ping picks an
//! older release when `HORIZON_OLDER_SERVERS` allows it, and otherwise the connection proceeds on
//! this build's protocol and the server answers for itself. A selection is an assertion about the
//! server, so it is checked against the same ping rather than trusted blindly; when the ping gives
//! no answer, the assertion stands.

use horizon_protocol::adapter::ServerVersion;
use std::sync::Mutex;

/// The variable that names the release to speak; see the module documentation.
pub const ENV: &str = "HORIZON_SERVER_VERSION";

/// What the multiplayer menu's Server Version page is called, in a log line or a refusal, so an
/// unusable choice says which knob to turn rather than blaming the environment for a click.
pub const MENU: &str = "Server Version menu";

/// What a value read from [`SETTING`] is called, so a choice the player made in an earlier run
/// blames neither the variable nor a click that did not happen in this one.
pub const SAVED: &str = "The saved setting";

/// Words for "speak this build's own protocol, and do not negotiate for another one".
const NATIVE_WORDS: [&str; 4] = ["native", "current", "off", "none"];

/// The one value that means "as if nothing were set".
const AUTO_WORD: &str = "auto";

/// Releases users ask for that this build has no translation for: `(name, protocol)`.
///
/// Kept so a request for one is answered with what is missing rather than "not recognized", and
/// never so that it becomes selectable: `a_release_with_no_translation_is_refused` checks this
/// list stays disjoint from the protocol table, so a release cannot be left here after its
/// adapter lands.
const UNSUPPORTED: [(&str, i32); 1] = [("26.4", 778)];

/// Releases proven on a loopback vanilla server by *this* build, by protocol number.
///
/// The archived Preview 38 build proved 773 to 777 with
/// `tools/starling-092/preview-java-versions/run_local.py`; that proof belongs to the old tree
/// and has not been re-run here, so the list is empty until it is. Adding a protocol means
/// running the harness for it, not editing this line.
const TESTED: [i32; 0] = [];

/// The releases that share one protocol number, as `docs/native-client.md` writes them
/// ("1.21.9/1.21.10"), beside the table variant that translates them.
///
/// Written out because [`ServerVersion::name`] reports one release per protocol, and naming a
/// sibling of it must not fail. `the_release_names_cover_the_table` ties this list to the
/// protocol table, so it cannot drift silently.
const RELEASES: [(ServerVersion, &[&str]); 13] = [
    (ServerVersion::V26_2, &["26.2"]),
    (ServerVersion::V26_1, &["26.1", "26.1.1", "26.1.2"]),
    (ServerVersion::V1_21_11, &["1.21.11"]),
    (ServerVersion::V1_21_10, &["1.21.9", "1.21.10"]),
    (ServerVersion::V1_21_8, &["1.21.7", "1.21.8"]),
    (ServerVersion::V1_21_6, &["1.21.6"]),
    (ServerVersion::V1_21_5, &["1.21.5"]),
    (ServerVersion::V1_21_4, &["1.21.4"]),
    (ServerVersion::V1_21_3, &["1.21.2", "1.21.3"]),
    (ServerVersion::V1_21_1, &["1.21", "1.21.1"]),
    (ServerVersion::V1_20_6, &["1.20.5", "1.20.6"]),
    (ServerVersion::V1_20_3, &["1.20.3", "1.20.4"]),
    (ServerVersion::V1_20_2, &["1.20.2"]),
];

/// The transport's admission policy is the source of truth for selectable versions.
fn selectable_versions() -> impl Iterator<Item = ServerVersion> {
    ServerVersion::ALL.into_iter().filter(|v| v.transport_admitted())
}

fn selectable_protocol(protocol: i32) -> Option<ServerVersion> {
    selectable_versions().find(|v| v.protocol() == protocol)
}

/// The request the game remembers, with the knob that made it, in [`ENV`]'s vocabulary, or `None`
/// while nothing has been asked for.
///
/// A lock, not the environment: the click happens on the render thread while the server list is
/// pinging in its own threads and the network thread reads the selection at join time, and
/// `std::env::set_var` would rewrite what all of them read (unsafe in Rust edition 2024 for exactly
/// that reason). The environment stays an input, read by `request`.
///
/// One field for the text and one for where it came from, so a refusal cannot say the menu when a
/// file said it: [`SETTING`] loads a value as [`Origin::Settings`] and a press over it as
/// [`Origin::Menu`], and whichever stands is the one that gets saved back.
static CHOSEN: Mutex<Option<(Origin, String)>> = Mutex::new(None);

/// Where the request in force came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The multiplayer menu's Server Version page, through [`set_chosen`].
    Menu,
    /// `HORIZON_SERVER_VERSION`, which is also what an unset environment means: the automatic
    /// rule.
    Env,
    /// A line of the player's settings, read by [`SETTING`] as the game loads them.
    Settings,
}

impl Origin {
    /// What the request is called in a log line or a reason.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Menu => MENU,
            Self::Env => ENV,
            Self::Settings => SAVED,
        }
    }
}

/// The choice, as text, or `None` while nothing was asked for. Poisoned once by a panic in a click
/// handler is no reason to lose the player's selection, so the lock's poison is ignored.
pub fn chosen() -> Option<String> {
    choice().map(|(_, text)| text)
}

/// The stored request and its origin, in one step: the two are never read apart, or a reason could
/// name a knob that did not make the choice it names.
fn choice() -> Option<(Origin, String)> {
    CHOSEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// Remember what a row of the page was pressed for, until [`clear_chosen`] or the settings forget
/// it.
///
/// A request that ends in a refusal is not stored, and comes back as `Err` for the caller to show:
/// pressing a row must not be able to put the client into a state where every join stops, which is
/// what storing an unsupported release would do. The page draws such a request as it is (a refusal
/// row) rather than as something to select.
pub fn set_chosen(text: &str) -> Result<(), Refusal> {
    remember(Origin::Menu, text)
}

/// The one rule for storing a request, whoever asked: [`classify`] decides whether the text means
/// anything this build can speak, and only then is it remembered. [`set_chosen`] and the settings
/// line (`SETTING`) both come through here, so a file read at startup cannot store what a click
/// would refuse, and vice versa.
fn remember(origin: Origin, text: &str) -> Result<(), Refusal> {
    let decision = classify(text);
    if let Decision::Refused(refusal) = decision {
        return Err(refusal);
    }
    *CHOSEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((origin, text.to_owned()));
    log::debug!("{} selects {text}: {decision:?}", origin.label());
    Ok(())
}

/// Forget the choice, whoever made it: the page's Reset, so `HORIZON_SERVER_VERSION` decides again
/// and the settings line goes with the choice (see the `SETTING` store).
pub fn clear_chosen() {
    let forgotten = CHOSEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    if let Some((origin, text)) = forgotten {
        log::debug!("{} forgotten: {text}, so {ENV} decides again", origin.label());
    }
}

/// The request in force, and where it came from. The remembered one first, whether a press made it
/// or the settings file held it: it is what the player last asked for, while the variable is what
/// was set before the game started.
fn request() -> (Origin, Option<String>) {
    if let Some((origin, text)) = choice() {
        return (origin, Some(text));
    }
    (Origin::Env, std::env::var(ENV).ok())
}

/// Why a request was not turned into a translation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// `HORIZON_SERVER_VERSION` is set to nothing usable: an empty or blank value.
    Blank,
    /// A release this build has no translation for, with the protocol it would need.
    Unsupported {
        /// The release name, as recorded in `UNSUPPORTED`.
        name: &'static str,
        /// The protocol number servers of that release report.
        protocol: i32,
    },
    /// Nothing in the protocol table answers to the name or number, so nothing is known about
    /// what it speaks.
    Unknown(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Blank => write!(f, "it names no release"),
            Self::Unsupported { name, protocol } => write!(
                f,
                "this build has no Java {name} translation (protocol {protocol}), so it cannot \
                 be selected"
            ),
            Self::Unknown(text) => write!(
                f,
                "{text} is not a release this build can translate (known: {})",
                known()
                    .iter()
                    .map(|(protocol, name)| format!("{name}={protocol}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

/// The lock every test that reads or writes the choice takes, so the screens built on this module
/// and these tests cannot press different rows at the same moment.
#[cfg(test)]
pub(crate) static STORE: Mutex<()> = Mutex::new(());

/// Take [`STORE`] for one test: the choice is process-wide, so a screen's tests and these take
/// it in turn.
#[cfg(test)]
pub(crate) fn lock_store() -> std::sync::MutexGuard<'static, ()> {
    STORE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The file the platform's settings stores share, next to `options.txt`: `horizon-extras.txt`,
/// named here as `horizon-discord` names it, since a crate above the engine does not import one.
/// The engine's own `horizon_client_render::extras::FILE` is the same string, and
/// `reconcile_version_select.py` fails if the two ever disagree.
const SETTING_FILE: &str = "horizon-extras.txt";

/// The one line this module owns in that file. Camel-cased like its neighbours
/// (`discordPresence`, `cosmeticsMine`), and checked against theirs by
/// `tools/starling-092/preview-java-versions/reconcile_version_select.py` so that no two stores
/// claim one key and no key merely starting like this one is taken either.
const SETTING_KEY: &str = "serverVersion";

/// The choice's settings line, so pressing a row outlives the game instead of the process.
///
/// Registered where the Horizon parts still in this crate register (`game/interface/player_hooks`),
/// before the engine seals its registries. What the engine does with it is fixed by the
/// `horizon_hooks::settings::Store` it implements: the engine hands over the lines of
/// `SETTING_FILE` as it loads the player's settings, and asks for them back as it saves them. So
/// this module never opens a file: a press changes `CHOSEN` on the render thread, and the line is
/// written later, on the thread that saves settings, which is the only reason a multithreaded
/// process can have a setting at all.
///
/// Both directions run the one rule: `remember` stores a text only if [`classify`] can speak it, so
/// a line from an older build, an edited file, or a release this build refused is dropped as
/// unreadable rather than becoming a request; and a stored choice is the only thing `save` writes,
/// so Reset takes the line out of the file with it.
pub static SETTING: Setting = Setting;

/// The store itself: stateless, since the choice it saves lives in the module's own lock.
pub struct Setting;

impl horizon_hooks::settings::Store for Setting {
    fn file(&self) -> &'static str {
        SETTING_FILE
    }

    /// The whole key: `horizon_hooks::settings` routes a file's lines by this, so a line whose key
    /// merely begins like ours belongs to whoever wrote it.
    fn owns(&self, key: &str) -> bool {
        key == SETTING_KEY
    }

    /// The player's file, as the game loads it. A value the rule refuses is left unread, which is
    /// what the trait asks of a line it cannot read: the setting stays as it was, which here is no
    /// setting at all, so the automatic rule and the variable keep answering as before.
    fn load(&self, key: &str, value: &str) {
        if !self.owns(key) || !first_player() {
            return;
        }
        if let Err(refusal) = remember(Origin::Settings, value) {
            log::warn!("{SAVED}: {refusal}");
        }
    }

    /// The line, if there is a choice to save. Automatic is stored as the word the rule reads,
    /// because pressing it is a choice that outranks the variable; with nothing chosen no line is
    /// written, and the engine's rewrite of the file leaves the old one out.
    fn save(&self, line: &mut dyn FnMut(&str, &str)) {
        if !first_player() {
            return;
        }
        if let Some(text) = chosen() {
            line(SETTING_KEY, &text);
        }
    }

    fn is_default(&self) -> bool {
        chosen().is_none()
    }
}

/// The splitscreen player whose file holds the line: one choice per process, so the first player's
/// settings own it and the others leave it alone (as `horizon-discord`'s switch does).
fn first_player() -> bool {
    horizon_hooks::seat() == 0
}

/// What `HORIZON_SERVER_VERSION` asked for, once checked against the protocol table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Nothing usable was set: the automatic rule decides.
    Auto,
    /// Speak this build's protocol, and forbid negotiating for another one.
    Native,
    /// Speak `version`, because it was named and the table can translate it.
    Pin(ServerVersion),
    /// The request names nothing this build can speak, for `reason`.
    Refused(Refusal),
}

/// Why a connection is not made, once the server's answer is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Denial {
    /// The request itself named nothing this build can speak.
    Refusal(Refusal),
    /// The server reports `seen`, which contradicts the request: `selected` is the release that
    /// was named, or `None` when the request was `native` (nothing but this build's own).
    Mismatch {
        /// The selected release, or `None` for `native`.
        selected: Option<ServerVersion>,
        /// The protocol the server reported.
        seen: i32,
    },
}

impl Denial {
    /// The reason shown for a request that came from the environment: [`Denial::reason_for`] with
    /// [`Origin::Env`], the wording for a setting the player has to clear.
    pub fn reason(&self, address: &str) -> String {
        self.reason_for(address, Origin::Env)
    }

    /// The reason shown for not connecting, naming both sides, which knob asked for it, and what to
    /// turn. Its text always contains "incompatible", which `reconnect::allowed` classifies as
    /// never worth retrying: a refusal the user has to answer is not a network hiccup.
    pub fn reason_for(&self, address: &str, origin: Origin) -> String {
        let current = ServerVersion::Current;
        let who = origin.label();
        // What the player can do about it, in the words of the thing they used: a variable to
        // clear, a row of the page to press again, or the Reset button, which is what takes a
        // saved line out of their settings file.
        let (is_set, clear) = match origin {
            Origin::Env => ("is set to", "Clear the setting"),
            Origin::Menu => ("asks to", "Pick Automatic"),
            Origin::Settings => ("is set to", "Press Reset"),
        };
        match self {
            Self::Refusal(Refusal::Unsupported { name, protocol }) => format!(
                "{who} asks for Java {name} (protocol {protocol}), which is incompatible with \
                 this build: it has no translation for that release. {clear} to join {address} \
                 as {} (protocol {}).",
                current.name(),
                current.protocol()
            ),
            Self::Refusal(refusal) => {
                format!("{who} is incompatible with joining {address}: {refusal}.")
            }
            Self::Mismatch {
                selected: Some(version),
                seen,
            } => format!(
                "{who} selects {} (protocol {}), which is incompatible with {address}: it \
                 reports {}. {clear} to join it as it speaks, or name the release it reports.",
                version.name(),
                version.protocol(),
                reported(*seen)
            ),
            Self::Mismatch {
                selected: None,
                seen,
            } => format!(
                "{who} {is_set} speak {} (protocol {}) without negotiating, which is \
                 incompatible with {address}: it reports {}. {clear} to join it as it speaks.",
                current.name(),
                current.protocol(),
                reported(*seen)
            ),
        }
    }
}

/// What the network thread does with a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Speak this build's protocol: nothing to translate.
    Native,
    /// Translate both ways for `version`.
    Translate(ServerVersion),
    /// Do not connect: `denial` is why, and [`Denial::reason`] is what to show.
    Abort(Denial),
}

/// The one answer a server gets: whether to offer it, and what to speak if it is joined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    /// Whether the server list may show this server as joinable.
    pub offered: bool,
    /// What the join does.
    pub action: Action,
}

/// The single rule, asked by the server list and by the join path alike.
///
/// `seen` is what the server's status ping reported, or `None` when nothing was asked or the ping
/// did not answer. `older_allowed` is the `HORIZON_OLDER_SERVERS` switch, which gates the automatic
/// rule only: naming a release is the user's own consent, and needs no switch.
pub fn verdict(decision: &Decision, seen: Option<i32>, older_allowed: bool) -> Verdict {
    match decision {
        Decision::Auto => auto(seen, older_allowed),
        Decision::Native => match seen {
            Some(seen) if seen != ServerVersion::Current.protocol() => {
                stop(Denial::Mismatch { selected: None, seen })
            }
            _ => Verdict {
                offered: true,
                action: Action::Native,
            },
        },
        Decision::Pin(version) if selectable_protocol(version.protocol()) != Some(*version) => {
            stop(Denial::Refusal(Refusal::Unknown(version.protocol().to_string())))
        }
        Decision::Pin(version) => match seen {
            // An assertion about the server that the server denies is not a licence to translate
            // for a protocol it does not speak.
            Some(seen) if seen != version.protocol() => {
                stop(Denial::Mismatch {
                    selected: Some(*version),
                    seen,
                })
            }
            _ => Verdict {
                offered: true,
                action: Action::Translate(*version),
            },
        },
        // Before the socket and before the ping: nothing to speak.
        Decision::Refused(refusal) => stop(Denial::Refusal(refusal.clone())),
    }
}

/// What the automatic rule made of a report before selections existed, unchanged: an older release
/// is adapted to only when the switch allows and the table knows it; a server outside the table, or
/// one the switch will not translate, is not offered but is still joined unadapted, letting the
/// server give its own refusal.
fn auto(seen: Option<i32>, older_allowed: bool) -> Verdict {
    let unadapted = |offered| Verdict {
        offered,
        action: Action::Native,
    };
    let Some(seen) = seen else {
        return unadapted(true);
    };
    if seen == ServerVersion::Current.protocol() {
        return unadapted(true);
    }
    match selectable_protocol(seen) {
        Some(version) if older_allowed => Verdict {
            offered: true,
            action: Action::Translate(version),
        },
        _ => unadapted(false),
    }
}

/// A connection that must not be made, which the list must not offer either.
fn stop(denial: Denial) -> Verdict {
    Verdict {
        offered: false,
        action: Action::Abort(denial),
    }
}

/// What a reported protocol is called: the release of that number, or the bare number when this
/// build has no variant for it.
fn reported(protocol: i32) -> String {
    match selectable_protocol(protocol) {
        Some(version) => format!("{} (protocol {protocol})", version.name()),
        None => format!("protocol {protocol}, which this build cannot translate"),
    }
}

/// One row of the multiplayer menu's Server Version page.
///
/// The rows are the same requests the environment can hold, so a click and a variable are two ways
/// of asking for one thing, and the single [`verdict`] rule answers both. Nothing here is a label:
/// the page that draws a row takes its release name from the protocol table and its words from the
/// translations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The automatic rule, and the default: negotiate from the status ping, as this tree did before
    /// selections existed.
    Auto,
    /// Speak this build's own protocol, and refuse a server that reports another.
    Native,
    /// An older release the protocol table can translate. `proven` says this build has a
    /// vanilla-server proof for it; an unproven row is labelled as untested rather than hidden,
    /// because the translation exists and the join may still fail.
    Release {
        /// The release to speak.
        version: ServerVersion,
        /// Whether the module's `TESTED` list holds its protocol.
        proven: bool,
    },
    /// A request the client is holding that names nothing it can speak, shown so the player can see
    /// what a refusal is and press off it. No row of the page selects this.
    Refused(Refusal),
}

impl Entry {
    /// The text [`classify`] reads this row as, and what [`set_chosen`] stores for it, in [`ENV`]'s
    /// vocabulary. `None` for a refusal, which is shown rather than asked for.
    pub fn request(&self) -> Option<&'static str> {
        match self {
            Self::Auto => Some(AUTO_WORD),
            Self::Native => Some(NATIVE_WORDS[0]),
            Self::Release { version, .. } => Some(version.name()),
            Self::Refused(_) => None,
        }
    }

    /// The protocol this row asks to speak, for the page to show beside the release name. `None`
    /// for the automatic rule, which has no one answer.
    pub fn protocol(&self) -> Option<i32> {
        match self {
            Self::Auto => None,
            Self::Native => Some(ServerVersion::Current.protocol()),
            Self::Release { version, .. } => Some(version.protocol()),
            Self::Refused(Refusal::Unsupported { protocol, .. }) => Some(*protocol),
            Self::Refused(_) => None,
        }
    }

    /// Whether pressing the row changes anything: a refusal is a report of the state, not a choice,
    /// and storing it would deny every join the player has not asked to be denied.
    pub fn selectable(&self) -> bool {
        !matches!(self, Self::Refused(_))
    }

    /// Whether this row is what `decision` asks for, which is how the page knows what to mark.
    pub fn matches(&self, decision: &Decision) -> bool {
        match (self, decision) {
            (Self::Auto, Decision::Auto) => true,
            (Self::Native, Decision::Native) => true,
            (Self::Release { version, .. }, Decision::Pin(pinned)) => pinned == version,
            (Self::Refused(held), Decision::Refused(now)) => held == now,
            _ => false,
        }
    }
}

/// The rows of the Server Version page, in the order the page draws them: the automatic rule first,
/// because it is the default and the answer when nothing was set; then this build's own protocol;
/// then every older release the protocol table can translate, newest first.
///
/// A release the table cannot translate gets no row of its own: `26.4` is in `UNSUPPORTED`, so it
/// is refused rather than offered, and the page would be promising a translation that does not
/// exist. The refusal row that is added last appears only while such a request is in force (from
/// `HORIZON_SERVER_VERSION`, say), so the player can see what is being refused and press off it.
/// Adding a row never moves the others.
pub fn menu() -> Vec<Entry> {
    let mut rows = vec![Entry::Auto, Entry::Native];
    rows.extend(
        selectable_versions()
            .filter(|version| *version != ServerVersion::Current)
            .map(|version| Entry::Release {
                version,
                proven: TESTED.contains(&version.protocol()),
            }),
    );
    if let Decision::Refused(refusal) = selection() {
        rows.push(Entry::Refused(refusal));
    }
    rows
}

/// Which row of `rows` the request in force is, or `None` when the page holds a request no row
/// spells (a refusal with its row removed, say). The page marks it, and joins on it unchanged.
pub fn selected_row(rows: &[Entry]) -> Option<usize> {
    let decision = selection();
    rows.iter().position(|row| row.matches(&decision))
}

/// Every release the protocol table can translate, newest first, as `(protocol, name)` pairs.
///
/// Derived from [`ServerVersion::ALL`], never listed here: a variant added to the table shows up
/// in this list, and in anything built on it, without an edit.
pub fn known() -> Vec<(i32, &'static str)> {
    selectable_versions()
        .map(|version| (version.protocol(), version.name()))
        .collect()
}

/// The releases to offer a user: the older ones this build has a proof for, newest first.
///
/// Narrower than [`known`] on purpose. Recognizing a protocol number says the client knows how to
/// renumber packets; it does not say a vanilla server of that release accepts the login, keeps
/// the chunks, or confirms movement, which is what `TESTED` records.
pub fn advertised() -> Vec<(i32, &'static str)> {
    selectable_versions()
        .filter(|version| *version != ServerVersion::Current)
        .filter(|version| TESTED.contains(&version.protocol()))
        .map(|version| (version.protocol(), version.name()))
        .collect()
}

/// What `text` asks for, checked against the protocol table. Pure, so it is testable without an
/// environment or a server.
pub fn classify(text: &str) -> Decision {
    let word = text.trim();
    if word.is_empty() {
        return Decision::Refused(Refusal::Blank);
    }
    let lower = word.to_lowercase();
    if lower == AUTO_WORD {
        return Decision::Auto;
    }
    if NATIVE_WORDS.contains(&lower.as_str()) {
        return Decision::Native;
    }
    // A request may carry a note ("26.4 (beta)"), so the first token is what names the release.
    let head = lower
        .split([' ', '(', '[', '=', ','])
        .next()
        .unwrap_or(lower.as_str());
    if head == ServerVersion::Current.name().to_lowercase() {
        return Decision::Native;
    }
    for (version, names) in RELEASES {
        if version.transport_admitted() && names.iter().any(|name| *name == head) {
            return Decision::Pin(version);
        }
    }
    for (name, protocol) in UNSUPPORTED {
        if name == head || lower == format!("java {name}") {
            return Decision::Refused(Refusal::Unsupported { name, protocol });
        }
    }
    // A protocol number is the unambiguous form; this build's own is a refusal to negotiate.
    if let Ok(protocol) = head.parse::<i32>() {
        return match selectable_protocol(protocol) {
            Some(ServerVersion::Current) => Decision::Native,
            Some(version) => Decision::Pin(version),
            None => not_translated(protocol, word),
        };
    }
    Decision::Refused(Refusal::Unknown(word.to_owned()))
}

/// A protocol number the table has no variant for: named as an unsupported release when this
/// build knows which one it belongs to, and unknown otherwise.
fn not_translated(protocol: i32, word: &str) -> Decision {
    for (name, at) in UNSUPPORTED {
        if at == protocol {
            return Decision::Refused(Refusal::Unsupported { name, protocol });
        }
    }
    Decision::Refused(Refusal::Unknown(word.to_owned()))
}

/// The request in force, without logging it: for a caller that asks once per server. The menu's
/// choice if it made one ([`set_chosen`]), otherwise `HORIZON_SERVER_VERSION` ([`classify`]),
/// otherwise the automatic rule.
pub fn selection() -> Decision {
    request().1.as_deref().map_or(Decision::Auto, classify)
}

/// The request in force, logged, and where it came from: the join path reads both at once, so the
/// reason it shows cannot name a knob the player did not turn. The list reads [`selection`]
/// instead, once per ping, and needs no line about it.
pub fn selected_with_origin() -> (Decision, Origin) {
    // Two steps, not one let-else: the else block of a `let` cannot name what its own pattern
    // binds, so the origin is taken out of the pair first and only then is the text unwrapped.
    let (origin, text) = request();
    let Some(text) = text else {
        return (Decision::Auto, origin);
    };
    let decision = classify(&text);
    if let Some(line) = report(origin, &text, &decision) {
        match &decision {
            Decision::Auto => log::debug!("{line}"),
            Decision::Native | Decision::Pin(_) => log::info!("{line}"),
            Decision::Refused(_) => log::error!("{line}"),
        }
    }
    (decision, origin)
}

/// The releases offered to a user, as a log fragment: their names, or the fact that there are none.
fn offer_list() -> String {
    let offered = advertised();
    if offered.is_empty() {
        return "nothing, as no older release has a vanilla-server proof in this build".to_owned();
    }
    offered
        .iter()
        .map(|(_, name)| (*name).to_owned())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What to say about a request, or `None` when it needs no comment. `origin` names where it came
/// from, so a log does not blame the variable for a click. Split out from
/// [`selected_with_origin`] so the
/// wording is testable without an environment or a menu choice.
fn report(origin: Origin, text: &str, decision: &Decision) -> Option<String> {
    let stated = format!("{}={text}", origin.label());
    match decision {
        Decision::Auto => Some(format!("{stated}: negotiating from the status ping")),
        Decision::Native => {
            Some(format!("{stated}: speaking this build's protocol, and nothing else"))
        }
        Decision::Pin(version) if TESTED.contains(&version.protocol()) => None,
        Decision::Pin(version) => Some(format!(
            "{stated}: {} (protocol {}) is selected but not proven on a vanilla server by this \
             build, which advertises {offers}",
            version.name(),
            version.protocol(),
            offers = offer_list()
        )),
        Decision::Refused(refusal) => Some(format!(
            "Ignoring {stated}: {refusal}. A join made anyway will be refused as incompatible."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_hooks::settings::Store as _;

    #[test]
    fn d5_selection_includes_every_base_protocol_in_original_order() {
        let expected = (764..=777).rev().collect::<Vec<i32>>();
        assert_eq!(selectable_versions().map(|v| v.protocol()).collect::<Vec<_>>(), expected);
        for id in 764..777 {
            let v = selectable_protocol(id).unwrap();
            assert_eq!(classify(&id.to_string()), Decision::Pin(v));
            assert_eq!(classify(v.name()), Decision::Pin(v));
        }
    }

    // Protocol 763 is an offline fixture, not a production negotiation target.
    #[test]
    fn d5_manual_and_persisted_763_are_refused() {
        let (_guard, _choice) = Choice::take();
        for raw in ["1.20", "1.20.1", "763", " 763 ", "763 (test)"] {
            assert!(matches!(classify(raw), Decision::Refused(_)), "{raw}");
            assert!(set_chosen(raw).is_err(), "{raw}");
            SETTING.load(SETTING_KEY, raw);
            assert!(chosen().is_none(), "{raw}");
        }
    }

    #[test]
    fn d5_no_763_in_menu_or_known_or_advertised() {
        let (_guard, _choice) = Choice::take();
        assert!(!menu().iter().any(|entry| entry.protocol() == Some(763)));
        assert!(!known().iter().any(|(id, _)| *id == 763));
        assert!(!advertised().iter().any(|(id, _)| *id == 763));
    }

    #[test]
    fn d5_auto_never_selects_763_and_764_still_works() {
        for allow in [false, true] {
            let got = verdict(&Decision::Auto, Some(763), allow);
            assert_eq!(got.action, Action::Native);
            assert!(!got.offered);
        }
        let ok = verdict(&Decision::Auto, Some(764), true);
        assert!(ok.offered);
        assert_eq!(ok.action, Action::Translate(ServerVersion::V1_20_2));
    }

    #[test]
    fn d5_a_recognized_candidate_cannot_be_pinned_directly() {
        if let Some(candidate) = ServerVersion::from_protocol(763) {
            for seen in [None, Some(763), Some(764)] {
                let got = verdict(&Decision::Pin(candidate), seen, true);
                assert!(!got.offered);
                assert!(matches!(got.action, Action::Abort(_)));
            }
        }
    }

    /// The expected action of a row, spelled out so the table below stays readable.
    const fn abort(denial: Denial) -> Action {
        Action::Abort(denial)
    }

    /// A request and a server disagree.
    const fn mismatch(selected: Option<ServerVersion>, seen: i32) -> Action {
        abort(Denial::Mismatch { selected, seen })
    }

    /// The request itself names nothing this build can speak.
    const fn refused(reason: Refusal) -> Action {
        abort(Denial::Refusal(reason))
    }

    /// `native` against a server that reports `seen`.
    const fn native_refuses(seen: i32) -> Action {
        abort(Denial::Mismatch { selected: None, seen })
    }

    /// The request for this build's own release, which has no translation and no adapter.
    const UNSUPPORTED_264: Refusal = Refusal::Unsupported {
        name: "26.4",
        protocol: 778,
    };

    /// The denial an aborted action carries.
    fn denial(action: &Action) -> &Denial {
        match action {
            Action::Abort(denial) => denial,
            other => panic!("no denial in {other:?}"),
        }
    }

    /// Whether a verdict lets the join connect at all, which the list calls "joinable".
    fn connects(verdict: &Verdict) -> bool {
        !matches!(verdict.action, Action::Abort(_))
    }

    /// The rule as a table: `(request, what the ping reported, HORIZON_OLDER_SERVERS, offered,
    /// action)`. Every mode a request can be in, against a server that agrees, disagrees, or never
    /// answered.
    const VERDICTS: [(&str, Option<i32>, bool, bool, Action); 19] = [
        // auto: what this tree did before selections existed, and still does.
        ("auto", Some(777), false, true, Action::Native),
        ("auto", Some(777), true, true, Action::Native),
        ("auto", Some(776), true, true, Action::Translate(ServerVersion::V26_2)),
        ("auto", Some(764), true, true, Action::Translate(ServerVersion::V1_20_2)),
        ("auto", Some(776), false, false, Action::Native),
        ("auto", Some(778), true, false, Action::Native),
        ("auto", Some(763), true, false, Action::Native),
        ("auto", None, true, true, Action::Native),
        // An empty value is a request that was made and cannot be honoured, not "unset".
        ("", None, true, false, refused(Refusal::Blank)),
        // native: this build's protocol, and no negotiation.
        ("native", Some(777), true, true, Action::Native),
        ("native", None, true, true, Action::Native),
        ("native", Some(776), true, false, native_refuses(776)),
        ("native", Some(778), false, false, native_refuses(778)),
        // pin: consent to translate, checked against the answer where there is one.
        ("26.2", Some(776), false, true, Action::Translate(ServerVersion::V26_2)),
        ("26.2", None, false, true, Action::Translate(ServerVersion::V26_2)),
        ("776", Some(776), true, true, Action::Translate(ServerVersion::V26_2)),
        ("26.2", Some(777), false, false, mismatch(Some(ServerVersion::V26_2), 777)),
        ("26.2", Some(764), false, false, mismatch(Some(ServerVersion::V26_2), 764)),
        // refused: stops before the socket, whatever the server says.
        ("26.4", Some(777), true, false, refused(UNSUPPORTED_264)),
    ];

    /// The five cases the rule is defined by: pin, native, auto, refused and mismatch, one row at
    /// a time, in both readings of the verdict.
    #[test]
    fn the_verdict_table_decides_every_mode() {
        for (request, seen, older_allowed, offered, action) in VERDICTS {
            let decision = classify(request);
            let got = verdict(&decision, seen, older_allowed);
            assert_eq!(got.action, action, "{request} with {seen:?}");
            assert_eq!(got.offered, offered, "{request} with {seen:?}");
        }
    }

    /// One function answers both callers, so it cannot offer a connection it refuses. For an
    /// explicit request the two answers are the same in both directions; only the automatic rule
    /// may not offer a server it still lets the user join unadapted.
    #[test]
    fn the_list_and_the_join_read_one_verdict() {
        for request in ["auto", "native", "26.2", "776", "26.4", "778", "", "junk"] {
            let decision = classify(request);
            for seen in [None, Some(763), Some(764), Some(776), Some(777), Some(778)] {
                for older_allowed in [false, true] {
                    let got = verdict(&decision, seen, older_allowed);
                    assert!(
                        !got.offered || connects(&got),
                        "{request} with {seen:?}: offered a connection it refuses"
                    );
                    if !matches!(decision, Decision::Auto) {
                        assert_eq!(
                            got.offered,
                            connects(&got),
                            "{request} with {seen:?}: a selection offers what it will not speak"
                        );
                    }
                }
            }
        }
    }

    /// The automatic rule never stops a connection: what it cannot translate is simply left to the
    /// server, which is how this tree behaved before selections existed.
    #[test]
    fn an_auto_rule_never_stops_a_connection() {
        for older_allowed in [false, true] {
            for seen in (758..790).map(Some).chain([None]) {
                let got = verdict(&Decision::Auto, seen, older_allowed);
                assert!(connects(&got), "auto stopped a connection at {seen:?}");
                match seen {
                    Some(seen)
                        if older_allowed
                            && selectable_protocol(seen)
                                .is_some_and(|v| v != ServerVersion::Current) =>
                    {
                        let version = selectable_protocol(seen).unwrap();
                        assert_eq!(got.action, Action::Translate(version), "{seen}");
                        assert!(got.offered, "{seen} is translatable and switched on");
                    }
                    Some(777) | None => assert!(got.offered, "{seen:?} is this build's protocol"),
                    _ => assert!(
                        !got.offered && got.action == Action::Native,
                        "{seen:?} must not be offered, and must not be translated"
                    ),
                }
            }
        }
    }

    /// `native` means one protocol: a server reporting another is not offered, and joining it by
    /// hand stops rather than negotiating behind the request.
    #[test]
    fn native_allows_this_builds_protocol_only() {
        let decision = classify("native");
        assert_eq!(
            verdict(&decision, Some(ServerVersion::Current.protocol()), true),
            Verdict {
                offered: true,
                action: Action::Native,
            }
        );
        for (version, _) in RELEASES {
            let seen = version.protocol();
            let got = verdict(&decision, Some(seen), true);
            assert!(!got.offered, "{} is offered under native", version.name());
            assert_eq!(got.action, native_refuses(seen), "{version:?}");
        }
    }

    /// A pin speaks one release: it is offered where the server agrees, switch or no switch, and
    /// refused everywhere else, including this build's own protocol. No silent fallback to native.
    #[test]
    fn a_pin_translates_the_release_it_names_only() {
        let decision = classify("26.2");
        assert_eq!(
            verdict(&decision, Some(776), false),
            Verdict {
                offered: true,
                action: Action::Translate(ServerVersion::V26_2),
            },
            "a selection is consent, so HORIZON_OLDER_SERVERS does not gate it"
        );
        for seen in [764, 772, 774, 777, 778] {
            let got = verdict(&decision, Some(seen), true);
            assert!(!got.offered, "a 26.2 pin offers protocol {seen}");
            assert_eq!(
                got.action,
                mismatch(Some(ServerVersion::V26_2), seen),
                "protocol {seen}"
            );
        }
        // With no answer to go on, the assertion stands: that is what selecting a release means.
        assert!(connects(&verdict(&decision, None, false)));
    }

    /// A request for 26.4 ends before the connection is made: not offered, not connected, for any
    /// answer, and the shown reason names the missing release rather than "bad input".
    #[test]
    fn an_unsupported_request_refuses_before_connecting() {
        let decision = classify("26.4");
        for seen in [None, Some(777), Some(778), Some(764)] {
            let got = verdict(&decision, seen, true);
            assert!(!got.offered, "26.4 was offered with {seen:?}");
            assert!(!connects(&got), "26.4 connected with {seen:?}");
            match &got.action {
                Action::Abort(Denial::Refusal(UNSUPPORTED_264)) => {}
                other => panic!("26.4 with {seen:?} gave {other:?}"),
            }
        }
        let reason = Denial::Refusal(UNSUPPORTED_264).reason("mc.example:25565");
        assert!(reason.contains("no translation for that release"), "{reason}");
        assert!(reason.contains("Java 26.4"), "{reason}");
        assert!(reason.contains("incompatible"), "{reason}");
        assert!(reason.contains("mc.example:25565"), "{reason}");
    }

    /// A mismatch names both sides and the setting to change, so a refused join is actionable, and
    /// it is worded so auto-reconnect leaves it alone.
    #[test]
    fn a_mismatch_names_both_sides() {
        let pinned = denial(&mismatch(Some(ServerVersion::V26_2), 777))
            .reason("play.example:25565");
        for want in [
            "26.2",
            "776",
            "26.3 (protocol 777)",
            "incompatible",
            "play.example:25565",
            ENV,
        ] {
            assert!(pinned.contains(want), "{want} missing from: {pinned}");
        }
        let native = denial(&native_refuses(776)).reason("old.example:25565");
        assert!(native.contains("26.2 (protocol 776)"), "{native}");
        assert!(native.contains("without negotiating"), "{native}");
        assert!(native.contains("incompatible"), "{native}");
        // A protocol this build cannot name is still described honestly.
        let unknown = denial(&mismatch(Some(ServerVersion::V26_2), 778))
            .reason("beta.example:25565");
        assert!(
            unknown.contains("protocol 778, which this build cannot translate"),
            "{unknown}"
        );
    }

    /// An unusable request is refused as itself, not downgraded to the automatic rule, and each
    /// kind of unusable request says what is wrong with it.
    #[test]
    fn a_refusal_is_not_a_fallback() {
        for (request, expected) in [
            ("", Refusal::Blank),
            ("   ", Refusal::Blank),
            ("junk", Refusal::Unknown("junk".to_owned())),
            ("1.7.10", Refusal::Unknown("1.7.10".to_owned())),
            ("26.4", UNSUPPORTED_264),
            ("778", UNSUPPORTED_264),
            ("763", Refusal::Unknown("763".to_owned())),
        ] {
            let got = verdict(&classify(request), Some(777), true);
            assert_eq!(got.action, refused(expected.clone()), "{request}");
            assert!(!got.offered, "{request} was offered anyway");
            let shown = denial(&got.action).reason("host.example:25565");
            assert!(shown.contains("incompatible"), "{shown}");
        }
    }

    /// `classify` follows the protocol table for every variant, by name and by number, and this
    /// build's own protocol is a refusal to negotiate rather than a pin.
    #[test]
    fn every_table_release_is_selected_by_name_and_number() {
        for version in selectable_versions() {
            let number = version.protocol().to_string();
            let expected = if version == ServerVersion::Current {
                Decision::Native
            } else {
                Decision::Pin(version)
            };
            assert_eq!(classify(&number), expected, "protocol {number}");
            assert_eq!(classify(version.name()), expected, "name {}", version.name());
        }
    }

    /// The releases that share a protocol all select the same translation, which is what the
    /// adapter documents ("26.1, 26.1.1 and 26.1.2: one protocol") and what a server list shows.
    /// [`ServerVersion::name`] reports only one release per protocol, so without this a request
    /// for `26.1` would be refused while `26.1.2` was accepted.
    #[test]
    fn a_shared_protocol_selects_one_translation_whatever_it_is_named() {
        for siblings in [
            &["26.1", "26.1.1", "26.1.2"][..],
            &["1.21.9", "1.21.10"][..],
            &["1.21.7", "1.21.8"][..],
            &["1.21.2", "1.21.3"][..],
            &["1.21", "1.21.1"][..],
            &["1.20.5", "1.20.6"][..],
            &["1.20.3", "1.20.4"][..],
        ] {
            let choices: Vec<Decision> = siblings.iter().map(|name| classify(name)).collect();
            for (name, choice) in siblings.iter().zip(&choices) {
                assert_eq!(choice, &choices[0], "{name} disagrees with {}", siblings[0]);
            }
            let version = match &choices[0] {
                Decision::Pin(version) => *version,
                other => panic!("{siblings:?} gave {other:?}"),
            };
            let got = verdict(&choices[0], Some(version.protocol()), false);
            assert_eq!(got.action, Action::Translate(version), "{siblings:?}");
            assert!(got.offered, "{siblings:?} is what the server reports");
        }
    }

    /// Every name in the sibling list belongs to a release of that variant's protocol, and the
    /// list covers the whole table except this build's own protocol. Adding a variant to
    /// `ServerVersion::ALL` fails here until its releases are written down, which is the point: a
    /// selection cannot be offered for a protocol nobody matched up.
    #[test]
    fn the_release_names_cover_the_table() {
        let mut listed: Vec<i32> = Vec::new();
        for (version, names) in RELEASES {
            assert_ne!(version, ServerVersion::Current, "nothing to translate");
            assert!(
                names.iter().any(|name| *name == version.name()),
                "{version:?} is named {}, which its list lacks",
                version.name()
            );
            for name in names {
                assert_eq!(classify(name), Decision::Pin(version), "{name}");
            }
            listed.push(version.protocol());
        }
        let table: Vec<i32> = selectable_versions()
            .filter(|version| *version != ServerVersion::Current)
            .map(|version| version.protocol())
            .collect();
        assert_eq!(listed, table, "the sibling list is not the protocol table");
    }

    /// A release this build cannot translate is refused in every shape it is asked for, and the
    /// register of such releases stays disjoint from the table that translates the rest.
    #[test]
    fn a_release_with_no_translation_is_refused() {
        for request in ["26.4", " 26.4 ", "26.4 (beta)", "java 26.4", "778", " 778 "] {
            let decision = classify(request);
            let Decision::Refused(refusal) = &decision else {
                panic!("{request} gave {decision:?}, not a refusal");
            };
            assert_eq!(*refusal, UNSUPPORTED_264, "{request}");
            assert!(refusal.to_string().contains("no Java 26.4"), "{refusal}");
        }
        for (name, protocol) in UNSUPPORTED {
            assert_eq!(
                selectable_protocol(protocol),
                None,
                "{name} is in the table after all"
            );
            assert!(
                !advertised().iter().any(|(at, _)| *at == protocol),
                "{name} is advertised without a translation"
            );
        }
    }

    /// Anything else that is not a release is refused without being guessed at, including a
    /// protocol just outside the table and a release this project has never translated.
    #[test]
    fn an_unrecognized_request_names_nothing() {
        for request in [
            "1.7.10", "763", "779", "26.30", "26.2.0", "1.21.99", "latest", "?", "26", "26.2x",
        ] {
            let decision = classify(request);
            let Decision::Refused(Refusal::Unknown(_)) = &decision else {
                panic!("{request} gave {decision:?}, not an unknown refusal");
            };
        }
        for request in ["", "   ", "\t"] {
            assert_eq!(classify(request), Decision::Refused(Refusal::Blank));
        }
    }

    /// `native` and `auto` are the two ways to ask for no translation, and neither pins a release.
    #[test]
    fn asking_for_this_build_selects_nothing() {
        for request in ["auto", "AUTO", " native", "current", "Off", "none", "26.3", "777"] {
            assert!(!matches!(classify(request), Decision::Pin(_)), "{request}");
        }
        assert_eq!(classify("auto"), Decision::Auto);
        assert_eq!(classify("native"), Decision::Native);
        assert_eq!(classify("26.3"), Decision::Native);
        assert_eq!(classify("777"), Decision::Native);
    }

    /// What a menu may offer is a subset of what the table knows, and today nothing: no older
    /// release has been proven on a vanilla server by this build.
    #[test]
    fn only_proven_releases_are_advertised() {
        let offered: Vec<i32> = advertised().iter().map(|(protocol, _)| *protocol).collect();
        for protocol in &offered {
            assert!(
                ServerVersion::from_protocol(*protocol).is_some(),
                "advertised {protocol} is not in the table"
            );
            assert!(
                !UNSUPPORTED.iter().any(|(_, at)| at == protocol),
                "advertised {protocol} has no translation"
            );
        }
        assert_eq!(offered, TESTED.to_vec(), "the offer is not the proof list");
        assert!(!offered.contains(&778), "26.4 must not be offered");
        assert_eq!(
            known().first().map(|(protocol, _)| *protocol),
            Some(ServerVersion::Current.protocol()),
            "the table is not newest first"
        );
    }

    /// The join's log states what a request means, and the refusal line says the connection will be
    /// refused: the log is the only place a user learns that 26.4 was not used.
    #[test]
    fn a_refusal_is_reported() {
        let env = Origin::Env;
        let line = report(env, "26.4", &classify("26.4")).expect("a refusal is worth a line");
        assert!(line.contains("Ignoring HORIZON_SERVER_VERSION=26.4"), "{line}");
        assert!(line.contains("no Java 26.4 translation"), "{line}");
        assert!(line.contains("refused as incompatible"), "{line}");
        let line = report(env, "26.2", &classify("26.2")).expect("an unproven pin warns");
        assert!(line.contains("not proven on a vanilla server"), "{line}");
        assert!(
            report(env, "native", &classify("native"))
                .is_some_and(|line| line.contains("nothing else")),
            "native says it will not negotiate"
        );
        assert!(
            report(env, "auto", &classify("auto"))
                .is_some_and(|line| line.contains("status ping")),
            "the automatic rule says what it does"
        );
    }

    /// Holds the store, empty, for one test: a choice left behind would change what the server
    /// list offers in a test that runs beside this one.
    struct Choice;

    impl Choice {
        fn take() -> (std::sync::MutexGuard<'static, ()>, Self) {
            (lock_store(), Self)
        }
    }

    impl Drop for Choice {
        fn drop(&mut self) {
            clear_chosen();
        }
    }

    /// What `HORIZON_SERVER_VERSION` asks for in this process, which the tests do not set.
    fn env_text() -> String {
        std::env::var(ENV).unwrap_or_else(|_| AUTO_WORD.to_owned())
    }

    /// The first row of the page is the automatic rule, which is what this tree did with no
    /// selection at all, so a player who never opens the page changes nothing by its existing.
    #[test]
    fn the_page_starts_on_the_rule_this_tree_had() {
        let (_guard, choice) = Choice::take();
        assert_eq!(Entry::Auto.request(), Some(AUTO_WORD));
        let rows = menu();
        assert_eq!(rows.first(), Some(&Entry::Auto), "the default is the page's first row");
        assert_eq!(rows.get(1), Some(&Entry::Native), "this build's own protocol is next");
        assert_eq!(selection(), classify(&env_text()), "nothing stored: the variable decides");
        if std::env::var_os(ENV).is_none() {
            assert_eq!(selection(), Decision::Auto, "an unset variable is the automatic rule");
            assert_eq!(selected_row(&rows), Some(0), "and the page marks its first row");
            for seen in [None, Some(763), Some(764), Some(776), Some(777), Some(778)] {
                for older_allowed in [false, true] {
                    assert_eq!(
                        verdict(&selection(), seen, older_allowed),
                        verdict(&Decision::Auto, seen, older_allowed),
                        "the default verdict is the rule that existed before the page: {seen:?}"
                    );
                }
            }
        }
        drop(choice);
    }

    /// Pressing a row stores the request in the module's own state and leaves the environment
    /// exactly as it found it: a click is not a rewrite of what every thread reads.
    #[test]
    fn a_press_remembers_the_choice_without_the_environment() {
        let (_guard, choice) = Choice::take();
        let before = std::env::var_os(ENV);
        assert!(chosen().is_none(), "the page starts with no choice of its own");
        assert_eq!(
            selected_with_origin().1,
            Origin::Env,
            "so the request in force is the variable's"
        );
        assert!(set_chosen("26.2").is_ok(), "a release the table can speak is stored");
        assert_eq!(chosen().as_deref(), Some("26.2"));
        assert_eq!(std::env::var_os(ENV), before, "storing a choice never writes the environment");
        assert_eq!(
            selected_with_origin().1,
            Origin::Menu,
            "and the request now comes from the page"
        );
        assert_eq!(selection(), Decision::Pin(ServerVersion::V26_2));
        drop(choice);
        assert_eq!(chosen(), None, "handing the store back clears the choice");
        assert_eq!(std::env::var_os(ENV), before, "and the environment was never touched");
    }

    /// The stored choice is the protocol the join speaks: the row marked on the page and the
    /// single rule agree, and the rule still refuses what the server contradicts.
    #[test]
    fn the_stored_choice_is_the_protocol_the_join_speaks() {
        let (_guard, choice) = Choice::take();
        for (text, version) in [
            ("26.2", ServerVersion::V26_2),
            ("1.21.8", ServerVersion::V1_21_8),
            ("764", ServerVersion::V1_20_2),
        ] {
            assert!(set_chosen(text).is_ok(), "{text}");
            let rows = menu();
            let at = selected_row(&rows).expect("the choice marks a row");
            assert_eq!(
                rows[at],
                Entry::Release {
                    version,
                    proven: TESTED.contains(&version.protocol())
                },
                "{text} marks the wrong row"
            );
            let spoken = verdict(&selection(), Some(version.protocol()), false);
            assert_eq!(spoken.action, Action::Translate(version), "{text}");
            assert!(spoken.offered, "{text} was not offered");
            // A server that reports another protocol is still a mismatch, chosen or not.
            let contradicted = verdict(&selection(), Some(777), true);
            assert_eq!(
                contradicted.action,
                mismatch(Some(version), 777),
                "{text} fell back instead of refusing"
            );
            assert!(!contradicted.offered, "{text} was offered against its server");
        }
        drop(choice);
    }

    /// Reset: the page stops choosing and the variable decides again, which is the only way back
    /// to the default for a player who set `HORIZON_SERVER_VERSION` before starting the game.
    #[test]
    fn reset_hands_the_decision_back_to_the_variable() {
        let (_guard, choice) = Choice::take();
        assert!(set_chosen("native").is_ok());
        assert_eq!(selection(), Decision::Native);
        clear_chosen();
        assert_eq!(chosen(), None, "reset leaves nothing stored");
        assert_eq!(
            selected_with_origin().1,
            Origin::Env,
            "and the request is the variable's again"
        );
        assert_eq!(selection(), classify(&env_text()), "reset restores the variable's answer");
        // A second reset changes nothing: it is not a way to select the automatic rule.
        clear_chosen();
        assert_eq!(selection(), classify(&env_text()));
        drop(choice);
    }

    /// A press cannot put the client into a state where every join is denied: an unusable request
    /// is refused to the page rather than stored, and a refusal the variable holds is still shown
    /// as one and still denies the join.
    #[test]
    fn the_page_refuses_to_store_a_refusal() {
        let (_guard, choice) = Choice::take();
        for text in ["26.4", "778", "junk", "", "1.7.10"] {
            let held = chosen();
            let refusal = set_chosen(text).unwrap_err();
            assert_eq!(chosen(), held, "storing {text} changed the choice anyway");
            assert_eq!(
                classify(text),
                Decision::Refused(refusal.clone()),
                "{text} was refused for the wrong reason"
            );
            let got = verdict(&classify(text), Some(777), true);
            assert!(!got.offered, "{text} was offered anyway");
            assert_eq!(got.action, refused(refusal.clone()), "{text} did not stop the join");
        }
        // The refusal is a row of the page when it is already in force, and it cannot be pressed.
        let unsupported = Entry::Refused(UNSUPPORTED_264.clone());
        assert!(!unsupported.selectable(), "a refusal is not a choice");
        assert_eq!(unsupported.request(), None, "nothing is stored for it");
        assert_eq!(unsupported.protocol(), Some(778), "it still names the protocol");
        assert!(!unsupported.matches(&Decision::Auto), "a refusal marks another row");
        assert!(unsupported.matches(&classify("26.4")), "a refusal does not mark itself");
        for row in menu() {
            assert!(
                !matches!(row, Entry::Refused(_)) || !row.selectable(),
                "a refusal was offered as a choice: {row:?}"
            );
        }
        drop(choice);
    }

    /// Every row that can be pressed asks, when stored, for exactly what it shows: one vocabulary
    /// for the page and the variable, so neither can drift from the rule.
    #[test]
    fn every_row_asks_for_what_it_shows() {
        let (_guard, choice) = Choice::take();
        let rows = menu();
        for (at, row) in rows.iter().enumerate() {
            let Some(text) = row.request() else {
                assert!(!row.selectable(), "{row:?} has no request but can be pressed");
                continue;
            };
            let expected = match row {
                Entry::Auto => Decision::Auto,
                Entry::Native => Decision::Native,
                Entry::Release { version, .. } => Decision::Pin(*version),
                Entry::Refused(_) => unreachable!("no request above"),
            };
            assert_eq!(classify(text), expected, "row {at} ({text}) means something else");
            assert!(set_chosen(text).is_ok(), "row {at} ({text}) could not be stored");
            assert_eq!(selection(), expected, "row {at} stored something else");
            assert_eq!(selected_row(&rows), Some(at), "row {at} is not the one marked");
            assert!(row.selectable(), "row {at} shows a request but cannot be pressed");
        }
        drop(choice);
    }

    /// The page lists the releases the protocol table can translate, each with a protocol, and no
    /// release it cannot speak: 26.4 is refused, never offered. A release without a vanilla-server
    /// proof is marked unproven rather than hidden, and only proven ones are advertised.
    #[test]
    fn the_page_lists_only_releases_the_table_translates() {
        let (_guard, choice) = Choice::take();
        let rows = menu();
        let releases: Vec<(i32, bool)> = rows
            .iter()
            .filter_map(|row| match row {
                Entry::Release { version, proven } => Some((version.protocol(), *proven)),
                _ => None,
            })
            .collect();
        assert_eq!(
            releases.len(),
            selectable_versions().count() - 1,
            "one row per older release"
        );
        for (protocol, proven) in &releases {
            assert!((764..777).contains(protocol), "protocol {protocol} on the page");
            assert_eq!(
                *proven,
                TESTED.contains(protocol),
                "protocol {protocol} is not marked as its proof"
            );
        }
        assert!(
            !releases.iter().any(|(protocol, _)| *protocol == 778),
            "26.4 was listed as a release to select"
        );
        assert!(
            !rows.iter().any(|row| row.request() == Some("26.4")),
            "26.4 was given a request to store"
        );
        let advertised = advertised();
        for (protocol, _) in &advertised {
            assert!(
                releases
                    .iter()
                    .any(|(at, proven)| at == protocol && *proven),
                "protocol {protocol} is advertised without a row marked proven"
            );
        }
        let current = ServerVersion::Current.protocol();
        assert_eq!(
            rows.iter().filter(|row| row.protocol() == Some(current)).count(),
            1,
            "this build's protocol is the Native row alone"
        );
        drop(choice);
    }

    /// A denial says which knob asked for it. Both wordings keep the words the reconnect rules and
    /// the player need: what was asked, what the server says, "incompatible", and what to change.
    #[test]
    fn a_denial_says_which_knob_asked_for_it() {
        let (_guard, choice) = Choice::take();
        let address = "old.example:25565";
        // The join path reads the request and its source together, so a choice made on the page is
        // answered as a choice made on the page.
        assert!(set_chosen("native").is_ok());
        let (decision, origin) = selected_with_origin();
        // Compared by reference: `decision` is still needed for `verdict` below, and a tuple
        // literal would move it out of the test.
        assert_eq!((&decision, origin), (&Decision::Native, Origin::Menu));
        let shown = verdict(&decision, Some(776), false).action;
        let menu_said = match shown {
            Action::Abort(denial) => denial.reason_for(address, origin),
            other => panic!("native against 26.2 should stop: {other:?}"),
        };
        assert!(menu_said.contains(MENU), "{menu_said}");
        assert!(menu_said.contains("incompatible"), "{menu_said}");
        assert!(!menu_said.contains(ENV), "the page blamed the variable: {menu_said}");
        let env = Denial::Mismatch {
            selected: Some(ServerVersion::V26_2),
            seen: 777,
        }
        .reason(address);
        let menu_wording = Denial::Mismatch {
            selected: Some(ServerVersion::V26_2),
            seen: 777,
        }
        .reason_for(address, Origin::Menu);
        for want in [ENV, "26.2", "776", "incompatible", address] {
            assert!(env.contains(want), "the variable wording lost {want}: {env}");
        }
        for want in [MENU, "26.2", "776", "incompatible", address] {
            assert!(menu_wording.contains(want), "the menu wording lost {want}: {menu_wording}");
        }
        assert!(!menu_wording.contains(ENV), "the menu blames the variable: {menu_wording}");
        assert!(!env.contains(MENU), "the variable blames the page: {env}");
        let line = report(Origin::Menu, "junk", &classify("junk")).expect("a refusal is a line");
        assert!(line.contains(MENU), "{line}");
        assert!(line.contains("incompatible"), "{line}");
        drop(choice);
    }

    /// The choice's line as `save` would write it, or `None` when it writes nothing.
    fn saved_line() -> Option<(String, String)> {
        let mut written = None;
        SETTING.save(&mut |key, value| written = Some((key.to_owned(), value.to_owned())));
        written
    }

    /// One line of a settings file, as `horizon_hooks::settings` routes it: only a key the store
    /// owns reaches it, and only after the split on the first `:`.
    fn read_line(line: &str) {
        let (key, value) = line.split_once(':').expect("a settings line has a key");
        if SETTING.owns(key.trim()) {
            SETTING.load(key.trim(), value.trim());
        }
    }

    /// A line read as the game loads the settings is the choice, is saved back unchanged, and knows
    /// it came from the file: a refusal after a restart does not tell the player to press a row
    /// they never pressed, nor blame a variable they never set.
    #[test]
    fn a_saved_line_round_trips_and_names_the_setting() {
        let (_guard, choice) = Choice::take();
        read_line("serverVersion:26.2");
        assert_eq!(chosen().as_deref(), Some("26.2"), "the line is the choice");
        assert!(!SETTING.is_default(), "a choice stands");
        assert_eq!(
            saved_line().as_ref().map(|(_, v)| v.as_str()),
            Some("26.2"),
            "the line says, once, what it read"
        );
        assert_eq!(saved_line().map(|(k, _)| k), Some(SETTING_KEY.to_owned()));
        let (decision, origin) = selected_with_origin();
        assert_eq!(decision, Decision::Pin(ServerVersion::V26_2));
        assert_eq!(origin, Origin::Settings);
        let address = "play.example";
        let said = Denial::Mismatch {
            selected: Some(ServerVersion::V26_2),
            seen: 777,
        }
        .reason_for(address, Origin::Settings);
        assert!(said.contains(SAVED), "{said}");
        assert!(said.contains("incompatible"), "{said}");
        assert!(said.contains("Press Reset"), "{said}");
        assert!(!said.contains(ENV), "a saved line blamed the variable: {said}");
        assert!(!said.contains(MENU), "a saved line blamed a press: {said}");
        drop(choice);
    }

    /// Backward compatibility: a file with no such line, which is every file written before this
    /// build, changes nothing: no choice, no line saved, the same answer the variable gave before
    /// the page existed.
    #[test]
    fn a_file_with_no_line_keeps_the_old_answers() {
        let (_guard, choice) = Choice::take();
        assert_eq!(chosen(), None);
        assert!(SETTING.is_default(), "with nothing chosen the file needs no line");
        assert_eq!(saved_line(), None, "nothing is written back");
        assert_eq!(
            selection(),
            classify(&env_text()),
            "the variable still decides, as before"
        );
        assert_eq!(selected_with_origin().1, Origin::Env);
        drop(choice);
    }

    /// A line this build would refuse is dropped rather than stored, and stays out of the file:
    /// `26.4` from a newer build, or junk from an editor, must not become a request that stops
    /// every join, nor a row the page offers.
    #[test]
    fn a_line_the_rule_refuses_is_not_stored_or_saved() {
        let (_guard, choice) = Choice::take();
        let rows = menu().len();
        for bad in ["26.4", "778", "junk", ""] {
            read_line(&format!("serverVersion:{bad}"));
            assert_eq!(chosen(), None, "{bad:?} was stored as a choice");
            assert!(SETTING.is_default(), "{bad:?} counts as a setting");
            assert_eq!(saved_line(), None, "{bad:?} was written back");
        }
        assert_eq!(menu().len(), rows, "a refused line adds no row");
        assert_eq!(
            selected_with_origin().0,
            classify(&env_text()),
            "the refused line changed what the join speaks"
        );
        drop(choice);
    }

    /// Pressing a row over a line read at startup replaces it, in memory and in what saves next,
    /// and its origin becomes the page: one line of one value, whichever knob made it.
    #[test]
    fn a_press_over_a_saved_line_is_the_one_that_saves() {
        let (_guard, choice) = Choice::take();
        read_line("serverVersion:26.2");
        assert!(set_chosen("native").is_ok());
        let (decision, origin) = selected_with_origin();
        assert_eq!(decision, Decision::Native);
        assert_eq!(origin, Origin::Menu, "the press is what stands");
        assert_eq!(chosen().as_deref(), Some("native"), "one text, not two");
        assert_eq!(
            saved_line().as_ref().map(|(_, v)| v.as_str()),
            Some("native"),
            "the saved line follows the press"
        );
        drop(choice);
    }

    /// Reset forgets the choice and leaves no line to save: the engine rewrites the file from the
    /// stores' lines, so ours goes with the choice while lines no store owns — another crate's, or
    /// the engine's — stay exactly where they were.
    #[test]
    fn reset_takes_the_line_out_and_leaves_other_hands_lines() {
        let (_guard, choice) = Choice::take();
        for line in "discordPresence:false\nserverVersion:26.2"
            .lines()
            .filter(|line| !line.is_empty())
        {
            read_line(line);
        }
        assert_eq!(chosen().as_deref(), Some("26.2"));
        assert!(!SETTING.is_default());
        clear_chosen();
        assert_eq!(chosen(), None, "the choice is gone");
        assert!(SETTING.is_default(), "so is the setting");
        // What the engine writes next, as `extras::Extras::save` does: its own lines, then the
        // stores'. Ours is not among them.
        let mut text = "fps:30\ndiscordPresence:false\n".to_owned();
        SETTING.save(&mut |key, value| {
            text.push_str(key);
            text.push(':');
            text.push_str(value);
            text.push('\n');
        });
        assert_eq!(text, "fps:30\ndiscordPresence:false\n", "the line did not come back");
        drop(choice);
    }

    /// The key belongs to this store alone: not to another crate's line, and not to a line whose
    /// key merely starts with it (`horizon_hooks::settings` routes on the whole key).
    #[test]
    fn the_key_is_this_stores_and_no_other() {
        let (_guard, choice) = Choice::take();
        assert!(SETTING.owns(SETTING_KEY));
        for other in [
            "serverVersionName",
            "ServerVersion",
            "discordPresence",
            "cosmeticsMine",
            "cosmeticsOthers",
            "cosmeticsHideFx",
            "horizonMarks",
            "horizonListed",
            "threeDSkinLayers",
            "emoteKey",
            "fps",
        ] {
            assert!(!SETTING.owns(other), "this store claims {other}");
        }
        assert_eq!(SAVED, "The saved setting", "and not one of the other two names");
        assert_ne!(SAVED, ENV);
        assert_ne!(SAVED, MENU);
        // A file line the store does not own cannot make a choice, however like ours it looks.
        read_line("serverVersionName:26.2");
        assert_eq!(chosen(), None);
        drop(choice);
    }
}
