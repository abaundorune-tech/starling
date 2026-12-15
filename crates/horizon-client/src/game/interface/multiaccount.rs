//! Local controls for background accounts. A server dialog cannot invoke these actions.
use super::Game;
use horizon_client::{
    dialog::{Action, AfterAction, Body, Button, Click, Control, Dialog, Input, Kind},
    text::Text,
};
use horizon_core::nbt::Tag;
use std::collections::{BTreeMap, VecDeque};

const PAGE_SIZE: usize = 5;

/// Bounded, translated categories: never expose raw authentication/network errors or tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    UnsupportedRoute,
    VerificationEnabled,
    Authorization,
    Duplicate,
    Resources,
    ResourcesChanged,
    LeaderChanged,
    Connection,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Status {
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
        Status::Failed(Failure::VerificationEnabled) => {
            "starling.multiaccount.verification_enabled"
        }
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

pub(super) enum Command {
    Start {
        key: String,
        leader: u64,
        address: Option<String>,
    },
    Create { name: String, leader: u64, address: Option<String> },
    Send { key: String, leader: u64, message: String },
    Bot { key: String, leader: u64, command: super::baritone_commands::Command },
    ToggleMovement { key: String, leader: u64, requested: super::split::movement_toggle::Mode, uuid: u128, name: String, target_session: Option<u64> },
    SelectFollowTarget { key: String, leader: u64, target: FollowTarget },
    Stop { key: String, leader: u64 },
    StopAll { leader: u64 },
    View { key: Option<String>, leader: u64 },
    ViewInventory { key: String, leader: u64 },
    Promote { key: Option<String>, leader: u64 },
}

impl Command {
    /// A queued click cannot control a replacement connection.
    pub(super) fn belongs_to(&self, current: Option<u64>) -> bool {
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
pub(super) struct FollowTarget {
    pub(super) uuid: u128,
    pub(super) name: String,
    /// Session of the clone that saw this player, not of the window owner.
    pub(super) clone_session: u64,
}

struct TargetPicker {
    key: String,
    account_page: usize,
    targets: Vec<FollowTarget>,
}

/// Read-only, periodically refreshed information from this account's own connection.
#[derive(Clone)]
pub(super) struct AccountSnapshot {
    /// Inventory indices 0..8 are the hotbar, 9..35 the main inventory.
    pub(super) inventory: Vec<Option<Tag>>,
    pub(super) selected: usize,
    pub(super) position: [f64; 3],
    pub(super) health: f32,
    pub(super) food: i32,
    pub(super) server: Option<String>,
    pub(super) follow_targets: Vec<FollowTarget>,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) status: BTreeMap<String, Status>,
    /// Refreshed from actual helper tasks and mirror bindings; never assumed on click.
    pub(super) movement_modes: BTreeMap<String, super::split::movement_toggle::Mode>,
    pub(super) follow_targets: BTreeMap<String, FollowTarget>,
    target_picker: Option<TargetPicker>,
    pub(super) snapshots: BTreeMap<String, AccountSnapshot>,
    /// Only the active local dashboard uses this; never trust it for server actions.
    pub(super) dashboard_key: Option<String>,
    pub(super) dashboard_page: usize,
    pub(super) dashboard_refresh: bool,
    pub(super) dashboard_refreshed: Option<std::time::Instant>,
    pub(super) failure_details: BTreeMap<String, String>,
    /// Only the selected account's most recent camera frame, on the visible device.
    pub(super) camera: Option<(String, std::sync::Arc<horizon_client::hud::pictures::Picture>)>,
    pub(super) camera_failed: Option<String>,
    pub(super) commands: VecDeque<Command>,
    /// The connection for which the visible state and outstanding commands were created.
    pub(super) leader: Option<u64>,
    /// `None` names the original host; a key names a separate connected game.
    pub(super) leader_key: Option<String>,
    /// Whether the process host is currently connected and can be selected again.
    pub(super) host_serial: Option<u64>,
    /// The last explicit leadership transfer failed its safety checks.
    pub(super) promote_failed: bool,
    /// A renderer handoff failed; show a translated explanation on the next open.
    pub(super) switch_failed: bool,
}

/// Standard inventory order: three main rows followed by the hotbar.
pub(super) fn inventory_slot(display: usize) -> usize {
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
        && !address.starts_with(horizon_client::net::FRIEND)
        && horizon_protocol::servers::parse_address(address).is_some()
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

impl Game<'_> {
    /// Local chat control. The reserved prefix is never sent to the server.
    pub(super) fn multiaccount_chat_command(&mut self, message: &str) -> bool {
        use super::split::chat_commands::{chat_command, ChatCommand};
        let Some(command) = chat_command(message) else { return false };
        let help = "§bStarling: /starclone <ник> say <текст> | cmd <команда> | bot <команда>";
        if !self.external_server() {
            self.chat_line(Text::literal(help));
            return true;
        }
        let serial = self.multiaccount.leader.or_else(|| self.remote.as_ref().map(|r| r.session.serial()));
        let Some(serial) = serial else { return true };
        let name = match &command {
            ChatCommand::Send { name, .. } | ChatCommand::Bot { name, .. } | ChatCommand::Mirror { name } => *name,
            ChatCommand::Help | ChatCommand::Invalid => {
                self.chat_line(Text::literal(help));
                return true;
            }
        };
        let mut found = self.multiaccount.status.iter().filter_map(|(key, status)| match status {
            Status::Online(player) if player.eq_ignore_ascii_case(name) => Some(key.clone()),
            _ => None,
        });
        let key = found.next();
        let unique = found.next().is_none();
        let is_bot = matches!(&command, ChatCommand::Bot { .. } | ChatCommand::Mirror { .. });
        let Some(key) = key.filter(|key| unique
            && (is_bot || self.multiaccount.leader_key.as_deref() != Some(key.as_str()))
            && self.split_account_key.as_deref() != Some(key.as_str())) else {
            self.chat_line(Text::literal("Starling: подключённый фоновый клон с таким ником не найден или выбор неоднозначен."));
            return true;
        };
        match command {
            ChatCommand::Mirror { .. } => {
                let Some(remote) = self.remote.as_ref() else { return true };
                self.multiaccount.commands.push_back(Command::Bot { key, leader: serial,
                    command: super::baritone_commands::Command::MirrorTarget { uuid: remote.profile } });
            }
            ChatCommand::Bot { text, .. } => {
                let input = format!("#{}", text.trim_start_matches('#'));
                let mut command = super::baritone_commands::parse(&input).expect("local prefix");
                if matches!(command, super::baritone_commands::Command::Follow(None)) {
                    let Some(remote) = self.remote.as_ref() else { return true };
                    command = super::baritone_commands::Command::FollowTarget {
                        uuid: remote.profile,
                        name: remote.profile_name.clone(),
                    };
                }
                self.multiaccount.commands.push_back(Command::Bot { key, leader: serial, command });
            }
            ChatCommand::Send { command: false, text, .. } if text.starts_with('/') => {
                self.chat_line(Text::literal("Starling: для команды сервера используйте cmd, а не say."));
            }
            ChatCommand::Send { command, text, .. } => {
                let message = if command { format!("/{}", text.trim_start_matches('/')) } else { text.to_owned() };
                self.multiaccount.commands.push_back(Command::Send { key, leader: serial, message });
            }
            _ => {}
        }
        self.chat_line(Text::literal("Starling: действие поставлено в очередь."));
        true
    }

    /// Refresh the live view at most once per second without replacing its editor.
    pub(super) fn refresh_multiaccount_dashboard(&mut self) {
        let now = std::time::Instant::now();
        if self.multiaccount.dashboard_refreshed.is_some_and(|at| now.saturating_duration_since(at) < std::time::Duration::from_secs(1)) { return; }
        let card = self.local_multiaccount_card_open();
        let list = self.local_multiaccount_list_open();
        if !card && !list { return; }
        self.multiaccount.dashboard_refreshed = Some(now);
        self.multiaccount.dashboard_refresh = true;
        let page = self.multiaccount.dashboard_page;
        if card {
            let key = self.multiaccount.dashboard_key.clone();
            let serial = self.multiaccount.leader.or_else(|| self.remote.as_ref().map(|r| r.session.serial()));
            if let (Some(key), Some(serial)) = (key, serial) {
                self.show_multiaccount_account_dialog(&key, page, serial);
            }
        } else {
            self.show_multiaccount_dialog(page);
        }
        self.multiaccount.dashboard_refresh = false;
    }

    /// The list is metadata only. Account keys select a session; no tokens enter the dialog.
    pub(super) fn show_multiaccount_dialog(&mut self, requested_page: usize) {
        let Some(remote) = self.remote.as_ref() else {
            return;
        };
        if !self.external_server() || (self.options.split_guest && self.split_account_key.is_none())
        {
            return;
        }
        let serial = if self.split_account_key.is_some() || self.multiaccount.leader_key.is_some() {
            let Some(serial) = self.multiaccount.leader else {
                return;
            };
            serial
        } else {
            self.multiaccount_transfer_serial
                .unwrap_or_else(|| remote.session.serial())
        };
        let active = horizon_client::accounts::player_key();
        let accounts = available_profiles(&horizon_client::accounts::profiles(), active.as_deref());
        let pages = accounts.len().div_ceil(PAGE_SIZE).max(1);
        let requested_page = requested_page.min(pages - 1);
        self.multiaccount.dashboard_page = requested_page;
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
        let online = self.multiaccount.status.values().filter(|status| matches!(status, Status::Online(_))).count();
        body.push(Body::Message {
            contents: Text::translate("starling.multiaccount.online_count", &[Text::literal(online.to_string())]),
            width: 240,
        });
        if self.multiaccount.switch_failed {
            body.push(Body::Message {
                contents: text("starling.multiaccount.view_failed"),
                width: 240,
            });
        }
        if self.multiaccount.promote_failed {
            body.push(Body::Message {
                contents: text("starling.multiaccount.promote_failed"),
                width: 240,
            });
        }
        // A just-created profile can still be saving, or saving may have failed.
        // Show its status even before it appears in the persisted profile list.
        for (key, status) in self.multiaccount.status.iter().filter(|(key, _)| {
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
                let status = self.multiaccount.status.get(&key).unwrap_or(&Status::Idle);
                actions.push(button(
                    Text::translate(
                        if self.multiaccount.leader_key.as_deref() == Some(key.as_str()) {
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
        if self.split_account_key.as_deref() != self.multiaccount.leader_key.as_deref() {
            actions.push(button(
                text("starling.multiaccount.view_leader"),
                "starling:multiaccount_view_leader",
                serial,
                None,
                requested_page,
            ));
        }
        if self.split_account_key.is_some() && self.multiaccount.host_serial.is_some() {
            actions.push(button(
                text("starling.multiaccount.view_host"),
                "starling:multiaccount_view_host",
                serial,
                None,
                requested_page,
            ));
        }
        if self.multiaccount.leader_key.is_some() && self.multiaccount.host_serial.is_some() {
            actions.push(button(
                text("starling.multiaccount.promote_host"),
                "starling:multiaccount_promote_host",
                serial,
                None,
                requested_page,
            ));
        }
        if self.multiaccount.status.values().any(|s| {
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
        let active = horizon_client::accounts::player_key();
        let Some(account) =
            available_profiles(&horizon_client::accounts::profiles(), active.as_deref())
            .into_iter()
            .find(|account| account.key() == key)
        else {
            self.show_multiaccount_dialog(page);
            return;
        };
        if self.multiaccount.dashboard_key.as_deref() != Some(key) {
            self.multiaccount.camera = None;
            self.multiaccount.camera_failed = None;
        }
        self.multiaccount.dashboard_key = Some(key.to_owned());
        self.multiaccount.dashboard_page = page;
        let status = self.multiaccount.status.get(key).unwrap_or(&Status::Idle);
        let choices = account_actions(status, self.split_account_key.as_deref() == Some(key));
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
        if matches!(status, Status::Failed(_)) && let Some(reason) = self.multiaccount.failure_details.get(key) {
            body.push(Body::Message { contents: Text::literal(reason.clone()), width: 240 });
        }
        if self.multiaccount.switch_failed {
            body.push(Body::Message {
                contents: text("starling.multiaccount.view_failed"),
                width: 240,
            });
        }
        if self.multiaccount.promote_failed {
            body.push(Body::Message {
                contents: text("starling.multiaccount.promote_failed"),
                width: 240,
            });
        }
        // Account selectors remain in this screen, so a different profile can be
        // inspected without closing the dashboard. The narrow layout stays scrollable.
        let profiles = available_profiles(&horizon_client::accounts::profiles(), active.as_deref());
        let mut actions = Vec::new();
        for other in profiles.iter().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
            let other_key = other.key();
            let other_status = self.multiaccount.status.get(&other_key).unwrap_or(&Status::Idle);
            let name = if other_key == key { format!("▶ {}", other.name()) } else { other.name().to_owned() };
            actions.push(button(
                Text::translate(status_key(other_status), &[Text::literal(name)]),
                "starling:multiaccount_select", serial, Some(&other_key), page,
            ));
        }
        if matches!(status, Status::Online(_))
            && self.multiaccount.leader_key.as_deref() != Some(key)
            && self.split_account_key.as_deref() != Some(key)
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
            for _ in 0..36 {
                body.push(Body::Item {
                    item: Tag::End, description: None, show_decorations: false,
                    show_tooltip: true, width: 18, height: 18,
                });
            }
        } else {
            body.push(Body::Message { contents: text("starling.multiaccount.inventory_small"), width: 180 });
        }
        if let Some(snapshot) = self.multiaccount.snapshots.get(key) {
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
        if matches!(status, Status::Online(_)) && self.split_account_key.as_deref() != Some(key) {
            actions.push(button(text("starling.multiaccount.inventory_short"), "starling:multiaccount_inventory", serial, Some(key), page));
        }
        if matches!(status, Status::Online(_)) && self.split_account_key.as_deref() != Some(key) {
            use super::split::movement_toggle::Mode;
            let target_name = self.multiaccount.follow_targets.get(key).map(|target| target.name.clone())
                .or_else(|| self.remote.as_ref().map(|remote| remote.profile_name.clone())).unwrap_or_default();
            actions.push(button(Text::translate("starling.baritone.choose_target", &[Text::literal(target_name)]),
                "starling:multiaccount_target", serial, Some(key), page));
            let mode = self.multiaccount.movement_modes.get(key).copied().unwrap_or_default();
            actions.push(button(text(if mode == Mode::Follow { "starling.baritone.follow_on" } else { "starling.baritone.follow_off" }), "starling:multiaccount_follow", serial, Some(key), page));
            actions.push(button(text(if mode == Mode::Mirror { "starling.baritone.mirror_on" } else { "starling.baritone.mirror_off" }), "starling:multiaccount_mirror", serial, Some(key), page));
            actions.push(button(text("starling.baritone.follow_stop_button"), "starling:multiaccount_follow_stop", serial, Some(key), page));
        }
        if matches!(status, Status::Online(_))
            && self.multiaccount.leader_key.as_deref() != Some(key)
        {
            actions.push(button(
                text("starling.multiaccount.promote_short"),
                "starling:multiaccount_promote",
                serial,
                Some(key),
                page,
            ));
        }
        if self.multiaccount.leader_key.as_deref() == Some(key) {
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
        if choices.stop && self.multiaccount.leader_key.as_deref() != Some(key) {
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
        let inputs = if matches!(status, Status::Online(_)) && self.split_account_key.as_deref() != Some(key)
            && self.multiaccount.leader_key.as_deref() != Some(key) {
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
                columns: 2,
            },
            title,
            external_title: None,
            can_close_with_escape: true,
            pause: false,
            after_action: AfterAction::Close,
            body,
            inputs,
        };
        if self.multiaccount.dashboard_refresh && self.replace_multiaccount_dialog(dialog.clone()) { return; }
        self.show_local_parsed_dialog(dialog);
    }

    /// The frozen list is only a choice aid: Split revalidates the clone session and
    /// visible entity before accepting it, even if the player leaves this screen open.
    fn show_follow_target_dialog(&mut self, serial: u64, requested: usize) {
        let Some(picker) = self.multiaccount.target_picker.as_ref() else { return };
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
            kind: Kind::MultiAction { actions, exit: None, columns: 1 },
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
            kind: Kind::MultiAction { actions: vec![submit, button(text("starling.multiaccount.back"), if adding { "starling:multiaccount_page" } else { "starling:multiaccount_account" }, serial, key, page)], exit: None, columns: 1 },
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
                columns: 1,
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
    pub(super) fn multiaccount_dialog_click(&mut self, id: &str, payload: Option<&Tag>) {
        let Some(serial) = field(payload, "session").and_then(|s| s.parse::<u64>().ok()) else {
            return;
        };
        if !self.external_server() || (self.options.split_guest && self.split_account_key.is_none())
        {
            return;
        }
        let current = if self.split_account_key.is_some() || self.multiaccount.leader_key.is_some()
        {
            self.multiaccount.leader
        } else {
            self.remote.as_ref().map(|r| {
                self.multiaccount_transfer_serial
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
                    || horizon_client::accounts::profiles().players().iter().any(|player| player.name().eq_ignore_ascii_case(name))
                    || self.options.player_name().eq_ignore_ascii_case(name)
                {
                    self.show_multiaccount_form(serial, None, page, true, true);
                    return;
                }
                let key = format!("offline:{name}");
                self.multiaccount.status.insert(key, Status::Preparing);
                self.multiaccount.commands.push_back(Command::Create { name: name.to_owned(), leader: serial, address: None });
            }
            "starling:multiaccount_message" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.multiaccount.status.get(&key), Some(Status::Online(_))) { return; }
                let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                self.show_multiaccount_form(serial, Some(&key), page, false, false);
            }
            "starling:multiaccount_send_inline" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.multiaccount.status.get(&key), Some(Status::Online(_))) { return; }
                let message = field(payload, "message").unwrap_or_default();
                if message.trim().is_empty() || message.chars().any(char::is_control) { return; }
                self.multiaccount.commands.push_back(Command::Send { key, leader: serial, message });
            }
            "starling:multiaccount_send" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.multiaccount.status.get(&key), Some(Status::Online(_))) { return; }
                let message = field(payload, "message").unwrap_or_default();
                if message.trim().is_empty() || message.chars().any(char::is_control) {
                    let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                    self.show_multiaccount_form(serial, Some(&key), page, false, true);
                    return;
                }
                self.multiaccount.commands.push_back(Command::Send { key, leader: serial, message });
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
                if !matches!(self.multiaccount.status.get(&key), Some(Status::Online(_))) { return; }
                let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                let targets = self.multiaccount.snapshots.get(&key).map(|s| s.follow_targets.clone()).unwrap_or_default();
                self.multiaccount.target_picker = Some(TargetPicker { key, account_page: page, targets });
                self.show_follow_target_dialog(serial, 0);
            }
            "starling:multiaccount_target_page" => {
                let Some(key) = field(payload, "account") else { return };
                if self.multiaccount.target_picker.as_ref().is_none_or(|picker| picker.key != key) { return; }
                let page = field(payload, "page").and_then(|s| s.parse().ok()).unwrap_or(0);
                self.show_follow_target_dialog(serial, page);
            }
            "starling:multiaccount_set_target" => {
                let Some(key) = field(payload, "account") else { return };
                let Some(index) = field(payload, "target_index").and_then(|s| s.parse::<usize>().ok()) else { return };
                let Some(picker) = self.multiaccount.target_picker.as_ref().filter(|picker| picker.key == key) else { return };
                let Some(target) = picker.targets.get(index).cloned() else { return };
                let page = picker.account_page;
                self.multiaccount.commands.push_back(Command::SelectFollowTarget { key: key.clone(), leader: serial, target });
                self.show_multiaccount_account_dialog(&key, page, serial);
            }
            "starling:multiaccount_address" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                let page = field(payload, "page")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                let active = horizon_client::accounts::player_key();
                let status = self.multiaccount.status.get(&key).unwrap_or(&Status::Idle);
                if account_actions(status, false).start
                    && available_profiles(&horizon_client::accounts::profiles(), active.as_deref())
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
                let status = self.multiaccount.status.get(&key).unwrap_or(&Status::Idle);
                if !account_actions(status, false).start {
                    return;
                }
                let active = horizon_client::accounts::player_key();
                if !available_profiles(&horizon_client::accounts::profiles(), active.as_deref())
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
                self.multiaccount.commands.push_back(Command::Start {
                    key: key.clone(),
                    leader: serial,
                    address,
                });
                self.multiaccount.status.insert(key, Status::Preparing);
            }
            "starling:multiaccount_stop" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                let Some(status) = self.multiaccount.status.get(&key) else {
                    return;
                };
                if !account_actions(status, false).stop
                    || self.multiaccount.leader_key.as_deref() == Some(key.as_str())
                {
                    return;
                }
                self.multiaccount.commands.push_back(Command::Stop {
                    key,
                    leader: serial,
                });
            }
            "starling:multiaccount_follow" | "starling:multiaccount_mirror" | "starling:multiaccount_follow_stop" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.multiaccount.status.get(&key), Some(Status::Online(_)))
                    || self.split_account_key.as_deref() == Some(key.as_str()) { return; }
                let Some(remote) = self.remote.as_ref() else { return; };
                if id == "starling:multiaccount_follow_stop" {
                    self.multiaccount.commands.push_back(Command::Bot { key, leader: serial, command: super::baritone_commands::Command::Stop });
                } else {
                    let requested = if id == "starling:multiaccount_follow" { super::split::movement_toggle::Mode::Follow }
                        else { super::split::movement_toggle::Mode::Mirror };
                    let selected = if requested == super::split::movement_toggle::Mode::Follow {
                        self.multiaccount.follow_targets.get(&key)
                    } else { None };
                    self.multiaccount.commands.push_back(Command::ToggleMovement {
                        key: key.clone(), leader: serial, requested,
                        uuid: selected.map_or(remote.profile, |target| target.uuid),
                        name: selected.map_or_else(|| remote.profile_name.clone(), |target| target.name.clone()),
                        target_session: selected.map(|target| target.clone_session),
                    });
                }
            }
            "starling:multiaccount_inventory" => {
                let Some(key) = field(payload, "account") else { return; };
                if !matches!(self.multiaccount.status.get(&key), Some(Status::Online(_)))
                    || self.split_account_key.as_deref() == Some(key.as_str()) { return; }
                self.multiaccount.commands.push_back(Command::ViewInventory { key, leader: serial });
            }
            "starling:multiaccount_view" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                let Some(status) = self.multiaccount.status.get(&key) else {
                    return;
                };
                if !account_actions(status, self.split_account_key.as_deref() == Some(&key)).view {
                    return;
                }
                self.multiaccount.commands.push_back(Command::View {
                    key: Some(key),
                    leader: serial,
                });
            }
            "starling:multiaccount_view_leader"
                if self.split_account_key.as_deref() != self.multiaccount.leader_key.as_deref() =>
            {
                self.multiaccount.commands.push_back(Command::View {
                    key: self.multiaccount.leader_key.clone(),
                    leader: serial,
                });
            }
            "starling:multiaccount_promote" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                if self.multiaccount.leader_key.as_deref() == Some(key.as_str())
                    || !matches!(self.multiaccount.status.get(&key), Some(Status::Online(_)))
                {
                    return;
                }
                self.multiaccount.commands.push_back(Command::Promote {
                    key: Some(key),
                    leader: serial,
                });
            }
            "starling:multiaccount_promote_host"
                if self.multiaccount.leader_key.is_some()
                    && self.multiaccount.host_serial.is_some() =>
            {
                self.multiaccount.commands.push_back(Command::Promote {
                    key: None,
                    leader: serial,
                });
            }
            "starling:multiaccount_view_host"
                if self.split_account_key.is_some() && self.multiaccount.host_serial.is_some() =>
            {
                self.multiaccount.commands.push_back(Command::View {
                    key: None,
                    leader: serial,
                });
            }
            "starling:multiaccount_stop_all" => {
                self.multiaccount
                    .commands
                    .push_back(Command::StopAll { leader: serial });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_inventory_order_has_each_slot_once_and_hotbar_last() {
        let slots: Vec<_> = (0..36).map(inventory_slot).collect();
        assert_eq!(&slots[..27], &(9..36).collect::<Vec<_>>());
        assert_eq!(&slots[27..], &(0..9).collect::<Vec<_>>());
    }

    #[test]
    fn direct_server_addresses_are_bounded_and_validated() {
        for valid in ["example.org", "example.org:25566", "[::1]:25565"] {
            assert!(valid_address(valid));
        }
        for invalid in ["", "bad host", "host:notaport", "host\n", horizon_client::net::FRIEND] {
            assert!(!valid_address(invalid));
        }
        assert!(!valid_address(&"a".repeat(256)));
    }

    #[test]
    fn offline_profiles_are_selectable_but_active_or_invalid_ones_are_not() {
        let accounts = starling_account::Accounts {
            offline: vec!["Leader".into(), "Guest_2".into(), "../bad".into()],
            ..Default::default()
        };
        let choices = available_profiles(&accounts, Some("offline:Leader"));
        assert_eq!(
            choices.iter().map(|p| p.key()).collect::<Vec<_>>(),
            ["offline:Guest_2"]
        );
        assert!(!available_profiles(&accounts, Some("offline:Guest_2"))
            .iter()
            .any(|p| p.key() == "offline:Guest_2"));
    }

    #[test]
    fn account_actions_follow_live_status_and_visible_seat() {
        let idle = account_actions(&Status::Idle, false);
        assert_eq!(
            idle,
            AccountActions {
                start: true,
                stop: false,
                view: false
            }
        );
        for status in [Status::Preparing] {
            assert_eq!(
                account_actions(&status, false),
                AccountActions {
                    start: false,
                    stop: true,
                    view: false
                }
            );
        }
        assert!(account_actions(&Status::Connecting("name".into()), false).view);
        assert!(!account_actions(&Status::Connecting("name".into()), true).view);
        let online = Status::Online("name".into());
        assert_eq!(
            account_actions(&online, false),
            AccountActions {
                start: false,
                stop: true,
                view: true
            }
        );
        assert_eq!(
            account_actions(&online, true),
            AccountActions {
                start: false,
                stop: true,
                view: false
            }
        );
        for status in [Status::Failed(Failure::Connection), Status::SplitActive] {
            assert_eq!(account_actions(&status, false), idle);
        }
    }

    #[test]
    fn failed_accounts_keep_a_specific_translation_and_can_retry() {
        let failures = [
            (
                Failure::UnsupportedRoute,
                "starling.multiaccount.unsupported_route",
            ),
            (
                Failure::VerificationEnabled,
                "starling.multiaccount.verification_enabled",
            ),
            (
                Failure::Authorization,
                "starling.multiaccount.authorization_failed",
            ),
            (Failure::Duplicate, "starling.multiaccount.duplicate"),
            (Failure::Resources, "starling.multiaccount.resources_failed"),
            (
                Failure::ResourcesChanged,
                "starling.multiaccount.resources_changed",
            ),
            (
                Failure::LeaderChanged,
                "starling.multiaccount.leader_changed",
            ),
            (Failure::Connection, "starling.multiaccount.failed"),
        ];
        for (reason, key) in failures {
            let status = Status::Failed(reason);
            assert_eq!(failure_key(&status), Some(key));
            assert!(account_actions(&status, false).start);
            assert!(!account_actions(&status, false).view);
        }
        assert_eq!(failure_key(&Status::Online("name".into())), None);
    }

    #[test]
    fn queued_actions_cannot_control_a_reconnected_leader() {
        for command in [
            Command::Start {
                key: "first".into(),
                leader: 17,
                address: Some("hub.example".into()),
            },
            Command::Stop {
                key: "first".into(),
                leader: 17,
            },
            Command::StopAll { leader: 17 },
            Command::Promote {
                key: Some("first".into()),
                leader: 17,
            },
            Command::Promote {
                key: None,
                leader: 17,
            },
            Command::View {
                key: Some("first".into()),
                leader: 17,
            },
            Command::View {
                key: None,
                leader: 17,
            },
        ] {
            assert!(command.belongs_to(Some(17)));
            assert!(!command.belongs_to(Some(18)));
            assert!(!command.belongs_to(None));
        }
    }

    #[test]
    fn action_payload_contains_only_the_account_key_and_connection_identity() {
        let value = payload(17, Some("account-key"), 2);
        assert_eq!(field(Some(&value), "session").as_deref(), Some("17"));
        assert_eq!(
            field(Some(&value), "account").as_deref(),
            Some("account-key")
        );
        assert_eq!(field(Some(&value), "page").as_deref(), Some("2"));
        assert!(field(Some(&value), "token").is_none());
    }
}
