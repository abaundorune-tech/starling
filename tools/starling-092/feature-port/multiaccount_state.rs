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
    VerificationEnabled,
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
