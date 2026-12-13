//! Local controls for background accounts. A server dialog cannot invoke these actions.
use sunrise_client::{
    dialog::{Action, AfterAction, Body, Button, Click, Control, Dialog, Input, Kind},
    text::Text,
};
use sunrise_core::nbt::Tag;
use std::collections::{BTreeMap, VecDeque};

const PAGE_SIZE: usize = 5;

/// Bounded, translated categories: never expose raw authentication/network errors or tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Failure {
    UnsupportedRoute,
    Authorization,
    Duplicate,
    Resources,
    ResourcesChanged,
    LeaderChanged,
    Connection,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::game) enum Status {
    #[default]
    Idle,
    Preparing,
    Connecting(String),
    Online(String),
    Failed(Failure),
    SplitActive,
}

/// Controls are derived from the current state, not from an earlier dialog snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AccountActions {
    start: bool,
    stop: bool,
    view: bool,
}

fn account_actions(status: &Status, visible: bool) -> AccountActions {
    match status {
        Status::Idle | Status::Failed(_) | Status::SplitActive => AccountActions {
            start: true,
            stop: false,
            view: false,
        },
        Status::Preparing => AccountActions {
            start: false,
            stop: true,
            view: false,
        },
        Status::Connecting(_) => AccountActions {
            start: false,
            stop: true,
            view: !visible,
        },
        Status::Online(_) => AccountActions {
            start: false,
            stop: true,
            view: !visible,
        },
    }
}

fn status_key(status: &Status) -> &'static str {
    match status {
        Status::Idle => "starling.multiaccount.status_idle",
        Status::Preparing => "starling.multiaccount.status_preparing",
        Status::Connecting(_) => "starling.multiaccount.status_connecting",
        Status::Online(_) => "starling.multiaccount.status_online",
        Status::Failed(_) => "starling.multiaccount.status_failed",
        Status::SplitActive => "starling.multiaccount.status_split",
    }
}

fn failure_key(status: &Status) -> Option<&'static str> {
    Some(match status {
        Status::Failed(Failure::UnsupportedRoute) => "starling.multiaccount.unsupported_route",
        Status::Failed(Failure::Authorization) => "starling.multiaccount.authorization_failed",
        Status::Failed(Failure::Duplicate) => "starling.multiaccount.duplicate",
        Status::Failed(Failure::Resources) => "starling.multiaccount.resources_failed",
        Status::Failed(Failure::ResourcesChanged) => "starling.multiaccount.resources_changed",
        Status::Failed(Failure::LeaderChanged) => "starling.multiaccount.leader_changed",
        Status::Failed(Failure::Connection) => "starling.multiaccount.failed",
        Status::SplitActive => "starling.multiaccount.split_active",
        _ => return None,
    })
}

pub(in crate::game) enum Command {
    Start {
        key: String,
        leader: u64,
        address: Option<String>,
    },
    Create { name: String, leader: u64, address: Option<String> },
    Send { key: String, leader: u64, message: String },
    Bot { key: String, leader: u64, command: super::multiaccount_baritone::Command },
    ToggleMovement { key: String, leader: u64, requested: super::multiaccount_movement::Mode, uuid: u128, name: String, target_session: Option<u64> },
    SelectFollowTarget { key: String, leader: u64, target: FollowTarget },
    Stop { key: String, leader: u64 },
    StopAll { leader: u64 },
    View { key: Option<String>, leader: u64 },
    ViewInventory { key: String, leader: u64 },
    Promote { key: Option<String>, leader: u64 },
}

impl Command {
    /// A queued click cannot control a replacement connection.
    pub(in crate::game) fn belongs_to(&self, current: Option<u64>) -> bool {
        let leader = match self {
            Self::Start { leader, .. }
            | Self::Create { leader, .. }
            | Self::Send { leader, .. }
            | Self::Bot { leader, .. }
            | Self::ToggleMovement { leader, .. }
            | Self::SelectFollowTarget { leader, .. }
            | Self::Stop { leader, .. }
            | Self::StopAll { leader }
            | Self::View { leader, .. }
            | Self::ViewInventory { leader, .. }
            | Self::Promote { leader, .. } => *leader,
        };
        current == Some(leader)
    }
}

#[derive(Clone, Debug)]
pub(in crate::game) struct FollowTarget {
    pub(in crate::game) uuid: u128,
    pub(in crate::game) name: String,
    /// Session of the clone that saw this player, not of the window owner.
    pub(in crate::game) clone_session: u64,
}

struct TargetPicker {
    key: String,
    account_page: usize,
    targets: Vec<FollowTarget>,
}

/// Read-only, periodically refreshed information from this account's own connection.
#[derive(Clone)]
pub(in crate::game) struct AccountSnapshot {
    /// Inventory indices 0..8 are the hotbar, 9..35 the main inventory.
    pub(in crate::game) inventory: Vec<Option<Tag>>,
    pub(in crate::game) selected: usize,
    pub(in crate::game) position: [f64; 3],
    pub(in crate::game) health: f32,
    pub(in crate::game) food: i32,
    pub(in crate::game) server: Option<String>,
    pub(in crate::game) follow_targets: Vec<FollowTarget>,
}

#[derive(Default)]
pub(in crate::game) struct State {
    pub(in crate::game) status: BTreeMap<String, Status>,
    /// Refreshed from actual helper tasks and mirror bindings; never assumed on click.
    pub(in crate::game) movement_modes: BTreeMap<String, super::multiaccount_movement::Mode>,
    pub(in crate::game) follow_targets: BTreeMap<String, FollowTarget>,
    target_picker: Option<TargetPicker>,
    pub(in crate::game) snapshots: BTreeMap<String, AccountSnapshot>,
    /// Only the active local dashboard uses this; never trust it for server actions.
    pub(in crate::game) dashboard_key: Option<String>,
    pub(in crate::game) dashboard_page: usize,
    pub(in crate::game) dashboard_refresh: bool,
    pub(in crate::game) dashboard_refreshed: Option<std::time::Instant>,
    pub(in crate::game) failure_details: BTreeMap<String, String>,
    /// Only the selected account's most recent camera frame, on the visible device.
    pub(in crate::game) camera: Option<(String, std::sync::Arc<sunrise_client::hud::pictures::Picture>)>,
    pub(in crate::game) camera_failed: Option<String>,
    pub(in crate::game) commands: VecDeque<Command>,
    /// Bounded local automation output to display on the window player.
    pub(in crate::game) reports: VecDeque<Text>,
    /// The connection for which the visible state and outstanding commands were created.
    pub(in crate::game) leader: Option<u64>,
    /// `None` names the original host; a key names a separate connected game.
    pub(in crate::game) leader_key: Option<String>,
    /// Whether the process host is currently connected and can be selected again.
    pub(in crate::game) host_serial: Option<u64>,
    /// The last explicit leadership transfer failed its safety checks.
    pub(in crate::game) promote_failed: bool,
    /// A renderer handoff failed; show a translated explanation on the next open.
    pub(in crate::game) switch_failed: bool,
}

/// Standard inventory order: three main rows followed by the hotbar.
pub(in crate::game) fn inventory_slot(display: usize) -> usize {
    if display < 27 { display + 9 } else { display - 27 }
}

/// Never offer the currently playing profile or malformed offline names.
fn available_profiles(
    accounts: &starling_account::Accounts,
    active: Option<&str>,
) -> Vec<starling_account::Player> {
    accounts
        .players()
        .into_iter()
        .filter(|player| {
            active != Some(player.key().as_str())
                && match player {
                    starling_account::Player::Offline(name) => starling_account::valid_offline_name(name),
                    starling_account::Player::Account(_) => true,
                }
        })
        .collect()
}

fn valid_address(address: &str) -> bool {
    !address.is_empty()
        && address.len() <= 255
        && !address.chars().any(char::is_whitespace)
        && !address.chars().any(char::is_control)
        && !address.starts_with(sunrise_client::net::FRIEND)
        && sunrise_protocol::servers::parse_address(address).is_some()
}

fn text(key: &str) -> Text {
    Text::translate(key, &[])
}

fn payload(serial: u64, key: Option<&str>, page: usize) -> Tag {
    let mut values = vec![
        ("session", Tag::String(serial.to_string().as_str().into())),
        ("page", Tag::String(page.to_string().as_str().into())),
    ];
    if let Some(key) = key {
        values.push(("account", Tag::String(key.into())));
    }
    Tag::compound(values)
}

fn button(label: Text, action: &str, serial: u64, key: Option<&str>, page: usize) -> Button {
    Button {
        label,
        tooltip: None,
        width: 200,
        action: Some(Action::Static(Click::Custom {
            id: action.into(),
            payload: Some(payload(serial, key, page)),
        })),
    }
}

fn field(payload: Option<&Tag>, name: &str) -> Option<String> {
    match payload?.get(name)? {
        Tag::String(value) => value.to_string().ok(),
        _ => None,
    }
}

#[cfg(target_os = "android")]
impl crate::game::ClientGame<'_> {
    /// Local chat control. The reserved prefix is never sent to the server.
    pub(in crate::game) fn multiaccount_chat_command(&mut self, message: &str) -> bool {
        use super::multiaccount_chat_commands::{chat_command, ChatCommand};
        let Some(command) = chat_command(message) else { return false };
        let help = "§bStarling: /starclone <ник> say <текст> | cmd <команда> | bot <команда>";
        if !self.external_server() {
            self.chat_line(Text::literal(help));
            return true;
        }
        let serial = self.client.multiaccount.leader.or_else(|| self.client.remote.as_ref().map(|r| r.session.serial()));
        let Some(serial) = serial else { return true };
        let name = match &command {
            ChatCommand::Send { name, .. } | ChatCommand::Bot { name, .. } | ChatCommand::Mirror { name } => *name,
            ChatCommand::Help | ChatCommand::Invalid => {
                self.chat_line(Text::literal(help));
                return true;
            }
        };
        let mut found = self.client.multiaccount.status.iter().filter_map(|(key, status)| match status {
            Status::Online(player) if player.eq_ignore_ascii_case(name) => Some(key.clone()),
            _ => None,
        });
        let key = found.next();
        let unique = found.next().is_none();
        let is_bot = matches!(&command, ChatCommand::Bot { .. } | ChatCommand::Mirror { .. });
        let Some(key) = key.filter(|key| unique
            && (is_bot || self.client.multiaccount.leader_key.as_deref() != Some(key.as_str()))
            && self.client.split_account_key.as_deref() != Some(key.as_str())) else {
            self.chat_line(Text::literal("Starling: подключённый фоновый клон с таким ником не найден или выбор неоднозначен."));
            return true;
        };
        match command {
            ChatCommand::Mirror { .. } => {
                let Some(remote) = self.client.remote.as_ref() else { return true };
                self.client.multiaccount.commands.push_back(Command::Bot { key, leader: serial,
                    command: super::multiaccount_baritone::Command::MirrorTarget { uuid: remote.profile } });
            }
            ChatCommand::Bot { text, .. } => {
                let input = format!("#{}", text.trim_start_matches('#'));
                let mut command = super::multiaccount_baritone::parse(&input).expect("local prefix");
                if matches!(command, super::multiaccount_baritone::Command::Follow(None)) {
                    let Some(remote) = self.client.remote.as_ref() else { return true };
                    command = super::multiaccount_baritone::Command::FollowTarget {
                        uuid: remote.profile,
                        name: remote.profile_name.clone(),
                    };
                }
                self.client.multiaccount.commands.push_back(Command::Bot { key, leader: serial, command });
            }
            ChatCommand::Send { command: false, text, .. } if text.starts_with('/') => {
                self.chat_line(Text::literal("Starling: для команды сервера используйте cmd, а не say."));
            }
            ChatCommand::Send { command, text, .. } => {
                let message = if command { format!("/{}", text.trim_start_matches('/')) } else { text.to_owned() };
                self.client.multiaccount.commands.push_back(Command::Send { key, leader: serial, message });
            }
            _ => {}
        }
        self.chat_line(Text::literal("Starling: действие поставлено в очередь."));
        true
    }

    /// Refresh the live view at most once per second without replacing its editor.
    pub(in crate::game) fn refresh_multiaccount_dashboard(&mut self) {
        let now = std::time::Instant::now();
        if self.client.multiaccount.dashboard_refreshed.is_some_and(|at| now.saturating_duration_since(at) < std::time::Duration::from_secs(1)) { return; }
        let card = self.local_multiaccount_card_open();
        let list = self.local_multiaccount_list_open();
        if !card && !list { return; }
        self.client.multiaccount.dashboard_refreshed = Some(now);
        self.client.multiaccount.dashboard_refresh = true;
        let page = self.client.multiaccount.dashboard_page;
        if card {
            let key = self.client.multiaccount.dashboard_key.clone();
            let serial = self.client.multiaccount.leader.or_else(|| self.client.remote.as_ref().map(|r| r.session.serial()));
            if let (Some(key), Some(serial)) = (key, serial) {
                self.show_multiaccount_account_dialog(&key, page, serial);
            }
        } else {
            self.show_multiaccount_dialog(page);
        }
        self.client.multiaccount.dashboard_refresh = false;
    }

    /// The list is metadata only. Account keys select a session; no tokens enter the dialog.
    pub(in crate::game) fn show_multiaccount_dialog(&mut self, requested_page: usize) {
        let Some(remote) = self.client.remote.as_ref() else {
            return;
        };
        if !self.external_server() || (self.client.multiaccount_background && self.client.split_account_key.is_none())
        {
            return;
        }
        let serial = if self.client.split_account_key.is_some() || self.client.multiaccount.leader_key.is_some() {
            let Some(serial) = self.client.multiaccount.leader else {
                return;
            };
            serial
        } else {
            self.client.multiaccount_transfer_serial
                .unwrap_or_else(|| remote.session.serial())
        };
        let active = sunrise_client::accounts::player_key();
        let accounts = available_profiles(&sunrise_client::accounts::profiles(), active.as_deref());
        let pages = accounts.len().div_ceil(PAGE_SIZE).max(1);
        let requested_page = requested_page.min(pages - 1);
        self.client.multiaccount.dashboard_page = requested_page;
        let mut body = vec![Body::Message {
            contents: text("starling.multiaccount.intro"),
            width: 240,
        }];
        let mut actions = vec![button(
            text("starling.multiaccount.add_profile"),
            "starling:multiaccount_add",
            serial,
            None,
            requested_page,
        )];
        let online = self.client.multiaccount.status.values().filter(|status| matches!(status, Status::Online(_))).count();
        body.push(Body::Message {
            contents: Text::translate("starling.multiaccount.online_count", &[Text::literal(online.to_string())]),
            width: 240,
        });
        if self.client.multiaccount.switch_failed {
            body.push(Body::Message {
                contents: text("starling.multiaccount.view_failed"),
                width: 240,
            });
        }
        if self.client.multiaccount.promote_failed {
            body.push(Body::Message {
                contents: text("starling.multiaccount.promote_failed"),
                width: 240,
            });
        }
        // A just-created profile can still be saving, or saving may have failed.
        // Show its status even before it appears in the persisted profile list.
        for (key, status) in self.client.multiaccount.status.iter().filter(|(key, _)| {
            key.starts_with("offline:") && !accounts.iter().any(|player| player.key().as_str() == key.as_str())
        }).take(5) {
            let name = key.strip_prefix("offline:").unwrap_or(key);
            body.push(Body::Message {
                contents: Text::translate(status_key(status), &[Text::literal(name.to_owned())]),
                width: 240,
            });
            if let Some(reason) = failure_key(status) {
                body.push(Body::Message { contents: text(reason), width: 240 });
            }
        }
        if accounts.is_empty() {
            body.push(Body::Message {
                contents: text("starling.multiaccount.no_accounts"),
                width: 240,
            });
        } else {
            let page = requested_page;
            for account in accounts.iter().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
                let key = account.key();
                let status = self.client.multiaccount.status.get(&key).unwrap_or(&Status::Idle);
                actions.push(button(
                    Text::translate(
                        if self.client.multiaccount.leader_key.as_deref() == Some(key.as_str()) {
                            "starling.multiaccount.status_leader"
                        } else {
                            status_key(status)
                        },
                        &[Text::literal(account.name().to_owned())],
                    ),
                    "starling:multiaccount_account",
                    serial,
                    Some(&key),
                    page,
                ));
            }
            if pages > 1 {
                body.push(Body::Message {
                    contents: Text::translate("starling.multiaccount.page_number", &[
                        Text::literal((page + 1).to_string()), Text::literal(pages.to_string()),
                    ]), width: 240,
                });
                if page > 0 {
                    actions.push(button(text("starling.multiaccount.previous"), "starling:multiaccount_page", serial, None, page - 1));
                }
                if page + 1 < pages {
                    actions.push(button(text("starling.multiaccount.next_page"), "starling:multiaccount_page", serial, None, page + 1));
                }
            }
        }
        if self.client.split_account_key.as_deref() != self.client.multiaccount.leader_key.as_deref() {
            actions.push(button(
                text("starling.multiaccount.view_leader"),
                "starling:multiaccount_view_leader",
                serial,
                None,
                requested_page,
            ));
        }
        if self.client.split_account_key.is_some() && self.client.multiaccount.host_serial.is_some() {
            actions.push(button(
                text("starling.multiaccount.view_host"),
                "starling:multiaccount_view_host",
                serial,
                None,
                requested_page,
            ));
        }
        if self.client.multiaccount.leader_key.is_some() && self.client.multiaccount.host_serial.is_some() {
            actions.push(button(
                text("starling.multiaccount.promote_host"),
                "starling:multiaccount_promote_host",
                serial,
                None,
                requested_page,
            ));
        }
        if self.client.multiaccount.status.values().any(|s| {
            matches!(
                s,
                Status::Preparing | Status::Connecting(_) | Status::Online(_)
            )
        }) {
            actions.push(button(
                text("starling.multiaccount.disconnect_all"),
                "starling:multiaccount_stop_all",
                serial,
                None,
                requested_page,
            ));
        }
        self.show_multiaccount_actions_dialog(text("starling.multiaccount.title"), body, actions, Vec::new());
    }

    /// Keep account operations in their own screen; every operation is checked again on click.
    fn show_multiaccount_account_dialog(&mut self, key: &str, page: usize, serial: u64) {
        let active = sunrise_client::accounts::player_key();
        let Some(account) =
            available_profiles(&sunrise_client::accounts::profiles(), active.as_deref())
            .into_iter()
            .find(|account| account.key() == key)
        else {
            self.show_multiaccount_dialog(page);
            return;
        };
        if self.client.multiaccount.dashboard_key.as_deref() != Some(key) {
            self.client.multiaccount.camera = None;
            self.client.multiaccount.camera_failed = None;
        }
        self.client.multiaccount.dashboard_key = Some(key.to_owned());
        self.client.multiaccount.dashboard_page = page;
        let status = self.client.multiaccount.status.get(key).unwrap_or(&Status::Idle);
        let choices = account_actions(status, self.client.split_account_key.as_deref() == Some(key));
        let name = account.name().to_owned();
        let mut body = vec![Body::Message {
            contents: Text::translate(status_key(status), &[Text::literal(name.clone())]),
            width: 240,
        }];
        if let Some(reason) = failure_key(status) {
            body.push(Body::Message {
                contents: text(reason),
                width: 240,
            });
        }
        if matches!(status, Status::Failed(_)) && let Some(reason) = self.client.multiaccount.failure_details.get(key) {
            body.push(Body::Message { contents: Text::literal(reason.clone()), width: 240 });
        }
        if self.client.multiaccount.switch_failed {
            body.push(Body::Message {
                contents: text("starling.multiaccount.view_failed"),
                width: 240,
            });
        }
        if self.client.multiaccount.promote_failed {
            body.push(Body::Message {
                contents: text("starling.multiaccount.promote_failed"),
                width: 240,
            });
        }
        // Account selectors remain in this screen, so a different profile can be
        // inspected without closing the dashboard. The narrow layout stays scrollable.
        let profiles = available_profiles(&sunrise_client::accounts::profiles(), active.as_deref());
        let mut actions = Vec::new();
        for other in profiles.iter().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
            let other_key = other.key();
            let other_status = self.client.multiaccount.status.get(&other_key).unwrap_or(&Status::Idle);
            let name = if other_key == key { format!("▶ {}", other.name()) } else { other.name().to_owned() };
            actions.push(button(
                Text::translate(status_key(other_status), &[Text::literal(name)]),
                "starling:multiaccount_select", serial, Some(&other_key), page,
            ));
        }
        if matches!(status, Status::Online(_))
            && self.client.multiaccount.leader_key.as_deref() != Some(key)
            && self.client.split_account_key.as_deref() != Some(key)
        {
            actions.push(Button {
                label: text("starling.multiaccount.send_short"), tooltip: None, width: 90,
                action: Some(Action::Custom { id: "starling:multiaccount_send_inline".into(), additions: Some(payload(serial, Some(key), page)) }),
            });
        }
        if matches!(status, Status::Online(_)) {
        // These bodies reserve the slots in both layouts. Their contents are read
        // from the latest account snapshot while drawing, not the leader's inventory.
        if self.gui_size().0 >= 200.0 {
            body.push(Body::Message { contents: text("starling.multiaccount.inventory_readonly"), width: 240 });
            for display in 0..36 {
                let item = self.client.multiaccount.snapshots.get(key)
                    .and_then(|snapshot| snapshot.inventory.get(inventory_slot(display)))
                    .and_then(Option::as_ref).cloned().unwrap_or(Tag::End);
                body.push(Body::Item {
                    item, description: None, show_decorations: true,
                    show_tooltip: true, width: 18, height: 18,
                });
            }
        } else {
            body.push(Body::Message { contents: text("starling.multiaccount.inventory_small"), width: 180 });
        }
        if let Some(snapshot) = self.client.multiaccount.snapshots.get(key) {
            let info = format!("{:.1}  •  {} / 20", snapshot.health, snapshot.food);
            body.push(Body::Message { contents: Text::translate("starling.multiaccount.vitals", &[Text::literal(info)]), width: 240 });
            let [x, y, z] = snapshot.position;
            body.push(Body::Message { contents: Text::translate("starling.multiaccount.position", &[Text::literal(format!("{x:.1}, {y:.1}, {z:.1}"))]), width: 240 });
            if let Some(server) = &snapshot.server {
                body.push(Body::Message { contents: Text::translate("starling.multiaccount.server", &[Text::literal(server.clone())]), width: 240 });
            }
        }
        }
        if choices.view {
            actions.push(button(
                text("starling.multiaccount.view_short"),
                "starling:multiaccount_view",
                serial,
                Some(key),
                page,
            ));
        }
        if matches!(status, Status::Online(_)) && self.client.split_account_key.as_deref() != Some(key) {
            actions.push(button(text("starling.multiaccount.inventory_short"), "starling:multiaccount_inventory", serial, Some(key), page));
        }
        if matches!(status, Status::Online(_)) && self.client.split_account_key.as_deref() != Some(key) {
            use super::multiaccount_movement::Mode;
            let target_name = self.client.multiaccount.follow_targets.get(key).map(|target| target.name.clone())
                .or_else(|| self.client.remote.as_ref().map(|remote| remote.profile_name.clone())).unwrap_or_default();
            actions.push(button(Text::translate("starling.baritone.choose_target", &[Text::literal(target_name)]),
                "starling:multiaccount_target", serial, Some(key), page));
            let mode = self.client.multiaccount.movement_modes.get(key).copied().unwrap_or_default();
            actions.push(button(text(if mode == Mode::Follow { "starling.baritone.follow_on" } else { "starling.baritone.follow_off" }), "starling:multiaccount_follow", serial, Some(key), page));
            actions.push(button(text(if mode == Mode::Mirror { "starling.baritone.mirror_on" } else { "starling.baritone.mirror_off" }), "starling:multiaccount_mirror", serial, Some(key), page));
            actions.push(button(text("starling.baritone.follow_stop_button"), "starling:multiaccount_follow_stop", serial, Some(key), page));
        }
        if matches!(status, Status::Online(_))
            && self.client.multiaccount.leader_key.as_deref() != Some(key)
        {
            actions.push(button(
                text("starling.multiaccount.promote_short"),
                "starling:multiaccount_promote",
                serial,
                Some(key),
                page,
            ));
        }
        if self.client.multiaccount.leader_key.as_deref() == Some(key) {
            body.push(Body::Message {
                contents: text("starling.multiaccount.is_leader"),
                width: 240,
            });
        }
        if choices.start {
            let label = if matches!(status, Status::Idle) {
                "starling.multiaccount.start_short"
            } else {
                "starling.multiaccount.retry_short"
            };
            actions.push(button(
                text(label),
                "starling:multiaccount_start",
                serial,
                Some(key),
                page,
            ));
        }
        if choices.start {
            actions.push(button(
                text("starling.multiaccount.custom_server"),
                "starling:multiaccount_address",
                serial,
                Some(key),
                page,
            ));
        }
        if choices.stop && self.client.multiaccount.leader_key.as_deref() != Some(key) {
            let label = match status {
                Status::Preparing | Status::Connecting(_) => "starling.multiaccount.cancel_short",
                _ => "starling.multiaccount.disconnect_short",
            };
            actions.push(button(
                text(label),
                "starling:multiaccount_stop",
                serial,
                Some(key),
                page,
            ));
        }
        actions.push(button(
            text("starling.multiaccount.back"),
            "starling:multiaccount_page",
            serial,
            None,
            page,
        ));
        let inputs = if matches!(status, Status::Online(_)) && self.client.split_account_key.as_deref() != Some(key)
            && self.client.multiaccount.leader_key.as_deref() != Some(key) {
            vec![Input { key: "message".into(), control: Control::Text {
                width: 240, label: text("starling.multiaccount.message_label"), label_visible: true,
                initial: String::new(), max_length: 256, multiline: None,
            }}]
        } else { Vec::new() };
        self.show_multiaccount_actions_dialog(
            Text::translate("starling.multiaccount.actions_title", &[Text::literal(name)]), body, actions, inputs,
        );
    }

    fn show_multiaccount_actions_dialog(
        &mut self,
        title: Text,
        body: Vec<Body>,
        mut actions: Vec<Button>,
        inputs: Vec<Input>,
    ) {
        for action in &mut actions { action.width = 116; }
        let exit = Button {
            label: text("gui.done"),
            tooltip: None,
            width: 200,
            action: None,
        };
        let dialog = Dialog {
            kind: Kind::MultiAction {
                actions,
                exit: Some(exit),
                columns: std::num::NonZeroUsize::new(2).unwrap(),
            },
            title,
            external_title: None,
            can_close_with_escape: true,
            pause: false,
            after_action: AfterAction::Close,
            body,
            inputs,
        };
        if self.client.multiaccount.dashboard_refresh && self.replace_multiaccount_dialog(dialog.clone()) { return; }
        self.show_local_parsed_dialog(dialog);
    }

    /// The frozen list is only a choice aid: Split revalidates the clone session and
    /// visible entity before accepting it, even if the player leaves this screen open.
    fn show_follow_target_dialog(&mut self, serial: u64, requested: usize) {
        let Some(picker) = self.client.multiaccount.target_picker.as_ref() else { return };
        let key = picker.key.clone();
        let account_page = picker.account_page;
        let targets = picker.targets.clone();
        let pages = targets.len().div_ceil(6).max(1);
        let page = requested.min(pages - 1);
        let mut body = vec![Body::Message { contents: text("starling.baritone.choose_target_help"), width: 240 }];
        if targets.is_empty() { body.push(Body::Message { contents: text("starling.baritone.no_targets"), width: 240 }); }
        let mut actions = Vec::new();
        for (index, target) in targets.iter().enumerate().skip(page * 6).take(6) {
            let values = Tag::compound(vec![
                ("session", Tag::String(serial.to_string().as_str().into())),
                ("account", Tag::String(key.as_str().into())),
                ("page", Tag::String(account_page.to_string().as_str().into())),
                ("target_index", Tag::String(index.to_string().as_str().into())),
            ]);
            actions.push(Button { label: Text::literal(target.name.clone()), tooltip: None, width: 200,
                action: Some(Action::Static(Click::Custom { id: "starling:multiaccount_set_target".into(), payload: Some(values) })) });
        }
        if page > 0 { actions.push(button(text("starling.multiaccount.previous"), "starling:multiaccount_target_page", serial, Some(&key), page - 1)); }
        if page + 1 < pages { actions.push(button(text("starling.multiaccount.next_page"), "starling:multiaccount_target_page", serial, Some(&key), page + 1)); }
        actions.push(button(text("starling.multiaccount.back"), "starling:multiaccount_account", serial, Some(&key), account_page));
        self.show_local_parsed_dialog(Dialog {
            kind: Kind::MultiAction { actions, exit: None, columns: std::num::NonZeroUsize::new(1).unwrap() },
            title: text("starling.baritone.target_title"), external_title: None,
            can_close_with_escape: true, pause: false, after_action: AfterAction::Close, body, inputs: Vec::new(),
        });
    }

    /// Local forms carry their connection and profile in immutable additions, never from a server.
    fn show_multiaccount_form(&mut self, serial: u64, key: Option<&str>, page: usize, adding: bool, invalid: bool) {
        let (title, help, label, action, input_key, limit) = if adding {
            ("starling.multiaccount.add_profile", "starling.multiaccount.add_help", "starling.multiaccount.nickname", "starling:multiaccount_create", "nickname", 16)
        } else {
            ("starling.multiaccount.send", "starling.multiaccount.send_help", "starling.multiaccount.message_label", "starling:multiaccount_send", "message", 256)
        };
        let mut body = vec![Body::Message { contents: text(help), width: 240 }];
        if invalid {
            body.push(Body::Message { contents: text("starling.multiaccount.input_invalid"), width: 240 });
        }
        let submit = Button {
            label: text(if adding { "starling.multiaccount.add_connect" } else { "starling.multiaccount.send" }),
            tooltip: None,
            width: 200,
            action: Some(Action::Custom { id: action.into(), additions: Some(payload(serial, key, page)) }),
        };
        self.show_local_parsed_dialog(Dialog {
            kind: Kind::MultiAction { actions: vec![submit, button(text("starling.multiaccount.back"), if adding { "starling:multiaccount_page" } else { "starling:multiaccount_account" }, serial, key, page)], exit: None, columns: std::num::NonZeroUsize::new(1).unwrap() },
            title: text(title), external_title: None, can_close_with_escape: true,
            pause: false, after_action: AfterAction::Close, body,
            inputs: vec![Input { key: input_key.into(), control: Control::Text {
                width: 240, label: text(label), label_visible: true,
                initial: String::new(), max_length: limit, multiline: None,
            }}],
        });
    }

    /// A separate connection can start at a hub or another address chosen locally.
    fn show_multiaccount_address_dialog(
        &mut self,
        key: &str,
        page: usize,
        serial: u64,
        invalid: bool,
    ) {
        let mut body = vec![Body::Message {
            contents: text("starling.multiaccount.address_help"),
            width: 240,
        }];
        if invalid {
            body.push(Body::Message {
                contents: text("starling.multiaccount.address_invalid"),
                width: 240,
            });
        }
        let connect = Button {
            label: text("starling.multiaccount.address_connect"),
            tooltip: None,
            width: 200,
            action: Some(Action::Custom {
                id: "starling:multiaccount_start_address".into(),
                additions: Some(payload(serial, Some(key), page)),
            }),
        };
        self.show_local_parsed_dialog(Dialog {
            kind: Kind::MultiAction {
                actions: vec![
                    connect,
                    button(
                        text("starling.multiaccount.back"),
                        "starling:multiaccount_account",
                        serial,
                        Some(key),
                        page,
                    ),
                ],
                exit: None,
                columns: std::num::NonZeroUsize::new(1).unwrap(),
            },
            title: text("starling.multiaccount.custom_server"),
            external_title: None,
            can_close_with_escape: true,
            pause: false,
            after_action: AfterAction::Close,
            body,
            inputs: vec![Input {
                key: "address".into(),
                control: Control::Text {
                    width: 240,
                    label: text("starling.multiaccount.address_label"),
                    label_visible: true,
                    initial: String::new(),
                    max_length: 255,
                    multiline: None,
                },
            }],
        });
    }

    /// Called only for locally opened dialogs. Stale dialog actions never cross connections.
    pub(in crate::game) fn multiaccount_dialog_click(&mut self, id: &str, payload: Option<&Tag>) {
        let Some(serial) = field(payload, "session").and_then(|s| s.parse::<u64>().ok()) else {
            return;
        };
        if !self.external_server() || (self.client.multiaccount_background && self.client.split_account_key.is_none())
        {
            return;
        }
        let current = if self.client.split_account_key.is_some() || self.client.multiaccount.leader_key.is_some()
        {
            self.client.multiaccount.leader
        } else {
            self.client.remote.as_ref().map(|r| {
                self.client.multiaccount_transfer_serial
                    .unwrap_or_else(|| r.session.serial())
            })
        };
        if current != Some(serial) {
            return;
        }
        match id {
            "starling:multiaccount_add" => {
                let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                self.show_multiaccount_form(serial, None, page, true, false);
            }
            "starling:multiaccount_create" => {
                let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                let name = field(payload, "nickname").unwrap_or_default();
                let name = name.trim();
                if !starling_account::valid_offline_name(name)
                    || sunrise_client::accounts::profiles().players().iter().any(|player| player.name().eq_ignore_ascii_case(name))
                    || self.options.player_name().eq_ignore_ascii_case(name)
                {
                    self.show_multiaccount_form(serial, None, page, true, true);
                    return;
                }
                let key = format!("offline:{name}");
                self.client.multiaccount.status.insert(key, Status::Preparing);
                self.client.multiaccount.commands.push_back(Command::Create { name: name.to_owned(), leader: serial, address: None });
            }
            "starling:multiaccount_message" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.client.multiaccount.status.get(&key), Some(Status::Online(_))) { return; }
                let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                self.show_multiaccount_form(serial, Some(&key), page, false, false);
            }
            "starling:multiaccount_send_inline" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.client.multiaccount.status.get(&key), Some(Status::Online(_))) { return; }
                let message = field(payload, "message").unwrap_or_default();
                if message.trim().is_empty() || message.chars().any(char::is_control) { return; }
                self.client.multiaccount.commands.push_back(Command::Send { key, leader: serial, message });
            }
            "starling:multiaccount_send" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.client.multiaccount.status.get(&key), Some(Status::Online(_))) { return; }
                let message = field(payload, "message").unwrap_or_default();
                if message.trim().is_empty() || message.chars().any(char::is_control) {
                    let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                    self.show_multiaccount_form(serial, Some(&key), page, false, true);
                    return;
                }
                self.client.multiaccount.commands.push_back(Command::Send { key, leader: serial, message });
            }
            "starling:multiaccount_page" => {
                let page = field(payload, "page")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                self.show_multiaccount_dialog(page);
            }
            "starling:multiaccount_account" | "starling:multiaccount_select" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                let page = field(payload, "page")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                self.show_multiaccount_account_dialog(&key, page, serial);
            }
            "starling:multiaccount_target" => {
                let Some(key) = field(payload, "account") else { return };
                if !matches!(self.client.multiaccount.status.get(&key), Some(Status::Online(_))) { return; }
                let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                let targets = self.client.multiaccount.snapshots.get(&key).map(|s| s.follow_targets.clone()).unwrap_or_default();
                self.client.multiaccount.target_picker = Some(TargetPicker { key, account_page: page, targets });
                self.show_follow_target_dialog(serial, 0);
            }
            "starling:multiaccount_target_page" => {
                let Some(key) = field(payload, "account") else { return };
                if self.client.multiaccount.target_picker.as_ref().is_none_or(|picker| picker.key != key) { return; }
                let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                self.show_follow_target_dialog(serial, page);
            }
            "starling:multiaccount_set_target" => {
                let Some(key) = field(payload, "account") else { return };
                let Some(index) = field(payload, "target_index").and_then(|s| s.parse::<usize>().ok()) else { return };
                let Some(picker) = self.client.multiaccount.target_picker.as_ref().filter(|picker| picker.key == key) else { return };
                let Some(target) = picker.targets.get(index).cloned() else { return };
                let page = picker.account_page;
                self.client.multiaccount.commands.push_back(Command::SelectFollowTarget { key: key.clone(), leader: serial, target });
                self.show_multiaccount_account_dialog(&key, page, serial);
            }
            "starling:multiaccount_address" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                let page = field(payload, "page")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                let active = sunrise_client::accounts::player_key();
                let status = self.client.multiaccount.status.get(&key).unwrap_or(&Status::Idle);
                if account_actions(status, false).start
                    && available_profiles(&sunrise_client::accounts::profiles(), active.as_deref())
                        .iter()
                        .any(|player| player.key() == key)
                {
                    self.show_multiaccount_address_dialog(&key, page, serial, false);
                }
            }
            "starling:multiaccount_start" | "starling:multiaccount_start_address" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                let status = self.client.multiaccount.status.get(&key).unwrap_or(&Status::Idle);
                if !account_actions(status, false).start {
                    return;
                }
                let active = sunrise_client::accounts::player_key();
                if !available_profiles(&sunrise_client::accounts::profiles(), active.as_deref())
                    .iter()
                    .any(|a| a.key() == key)
                {
                    return;
                }
                let address = if id == "starling:multiaccount_start_address" {
                    let raw = field(payload, "address").unwrap_or_default();
                    let address = raw.trim();
                    if !valid_address(address) {
                        let page = field(payload, "page")
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0);
                        self.show_multiaccount_address_dialog(&key, page, serial, true);
                        return;
                    }
                    Some(address.to_owned())
                } else {
                    None
                };
                self.client.multiaccount.commands.push_back(Command::Start {
                    key: key.clone(),
                    leader: serial,
                    address,
                });
                self.client.multiaccount.status.insert(key, Status::Preparing);
            }
            "starling:multiaccount_stop" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                let Some(status) = self.client.multiaccount.status.get(&key) else {
                    return;
                };
                if !account_actions(status, false).stop
                    || self.client.multiaccount.leader_key.as_deref() == Some(key.as_str())
                {
                    return;
                }
                self.client.multiaccount.commands.push_back(Command::Stop {
                    key,
                    leader: serial,
                });
            }
            "starling:multiaccount_follow" | "starling:multiaccount_mirror" | "starling:multiaccount_follow_stop" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.client.multiaccount.status.get(&key), Some(Status::Online(_)))
                    || self.client.split_account_key.as_deref() == Some(key.as_str()) { return; }
                let Some(remote) = self.client.remote.as_ref() else { return; };
                if id == "starling:multiaccount_follow_stop" {
                    self.client.multiaccount.commands.push_back(Command::Bot { key, leader: serial, command: super::multiaccount_baritone::Command::Stop });
                } else {
                    let requested = if id == "starling:multiaccount_follow" { super::multiaccount_movement::Mode::Follow }
                        else { super::multiaccount_movement::Mode::Mirror };
                    let selected = if requested == super::multiaccount_movement::Mode::Follow {
                        self.client.multiaccount.follow_targets.get(&key)
                    } else { None };
                    self.client.multiaccount.commands.push_back(Command::ToggleMovement {
                        key: key.clone(), leader: serial, requested,
                        uuid: selected.map_or(remote.profile, |target| target.uuid),
                        name: selected.map_or_else(|| remote.profile_name.clone(), |target| target.name.clone()),
                        target_session: selected.map(|target| target.clone_session),
                    });
                }
            }
            "starling:multiaccount_inventory" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.client.multiaccount.status.get(&key), Some(Status::Online(_)))
                    || self.client.split_account_key.as_deref() == Some(key.as_str()) { return; }
                self.client.multiaccount.commands.push_back(Command::ViewInventory { key, leader: serial });
            }
            "starling:multiaccount_view" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                let Some(status) = self.client.multiaccount.status.get(&key) else {
                    return;
                };
                if !account_actions(status, self.client.split_account_key.as_deref() == Some(&key)).view {
                    return;
                }
                self.client.multiaccount.commands.push_back(Command::View {
                    key: Some(key),
                    leader: serial,
                });
            }
            "starling:multiaccount_view_leader"
                if self.client.split_account_key.as_deref() != self.client.multiaccount.leader_key.as_deref() =>
            {
                self.client.multiaccount.commands.push_back(Command::View {
                    key: self.client.multiaccount.leader_key.clone(),
                    leader: serial,
                });
            }
            "starling:multiaccount_promote" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                if self.client.multiaccount.leader_key.as_deref() == Some(key.as_str())
                    || !matches!(self.client.multiaccount.status.get(&key), Some(Status::Online(_)))
                {
                    return;
                }
                self.client.multiaccount.commands.push_back(Command::Promote {
                    key: Some(key),
                    leader: serial,
                });
            }
            "starling:multiaccount_promote_host"
                if self.client.multiaccount.leader_key.is_some()
                    && self.client.multiaccount.host_serial.is_some() =>
            {
                self.client.multiaccount.commands.push_back(Command::Promote {
                    key: None,
                    leader: serial,
                });
            }
            "starling:multiaccount_view_host"
                if self.client.split_account_key.is_some() && self.client.multiaccount.host_serial.is_some() =>
            {
                self.client.multiaccount.commands.push_back(Command::View {
                    key: None,
                    leader: serial,
                });
            }
            "starling:multiaccount_stop_all" => {
                self.client.multiaccount
                    .commands
                    .push_back(Command::StopAll { leader: serial });
            }
            _ => {}
        }
    }
}
