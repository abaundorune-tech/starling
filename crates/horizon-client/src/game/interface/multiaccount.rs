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
    Stop { key: String, leader: u64 },
    StopAll { leader: u64 },
    View { key: Option<String>, leader: u64 },
    Promote { key: Option<String>, leader: u64 },
}

impl Command {
    /// A queued click cannot control a replacement connection.
    pub(super) fn belongs_to(&self, current: Option<u64>) -> bool {
        let leader = match self {
            Self::Start { leader, .. }
            | Self::Stop { leader, .. }
            | Self::StopAll { leader }
            | Self::View { leader, .. }
            | Self::Promote { leader, .. } => *leader,
        };
        current == Some(leader)
    }
}

#[derive(Default)]
pub(super) struct State {
    pub(super) status: BTreeMap<String, Status>,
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
        let mut body = vec![Body::Message {
            contents: text("starling.multiaccount.intro"),
            width: 240,
        }];
        let mut actions = Vec::new();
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
        if accounts.is_empty() {
            body.push(Body::Message {
                contents: text("starling.multiaccount.no_accounts"),
                width: 240,
            });
        } else {
            let pages = accounts.len().div_ceil(PAGE_SIZE);
            let page = requested_page.min(pages - 1);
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
                actions.push(button(
                    text("starling.multiaccount.next"),
                    "starling:multiaccount_page",
                    serial,
                    None,
                    (page + 1) % pages,
                ));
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
        self.show_multiaccount_actions_dialog(text("starling.multiaccount.title"), body, actions);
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
        let mut actions = Vec::new();
        if choices.view {
            actions.push(button(
                Text::translate(
                    "starling.multiaccount.view_named",
                    &[Text::literal(name.clone())],
                ),
                "starling:multiaccount_view",
                serial,
                Some(key),
                page,
            ));
        }
        if matches!(status, Status::Online(_))
            && self.multiaccount.leader_key.as_deref() != Some(key)
        {
            actions.push(button(
                Text::translate(
                    "starling.multiaccount.promote_named",
                    &[Text::literal(name.clone())],
                ),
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
                "starling.multiaccount.start_named"
            } else {
                "starling.multiaccount.retry_named"
            };
            actions.push(button(
                Text::translate(label, &[Text::literal(name.clone())]),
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
                Status::Preparing => "starling.multiaccount.stop_preparing",
                Status::Connecting(_) => "starling.multiaccount.stop_connecting",
                _ => "starling.multiaccount.stop_online",
            };
            actions.push(button(
                Text::translate(label, &[Text::literal(name.clone())]),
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
        self.show_multiaccount_actions_dialog(
            Text::translate(
                "starling.multiaccount.actions_title",
                &[Text::literal(name)],
            ),
            body,
            actions,
        );
    }

    fn show_multiaccount_actions_dialog(
        &mut self,
        title: Text,
        body: Vec<Body>,
        actions: Vec<Button>,
    ) {
        let exit = Button {
            label: text("gui.done"),
            tooltip: None,
            width: 200,
            action: None,
        };
        self.show_local_parsed_dialog(Dialog {
            kind: Kind::MultiAction {
                actions,
                exit: Some(exit),
                columns: 1,
            },
            title,
            external_title: None,
            can_close_with_escape: true,
            pause: false,
            after_action: AfterAction::Close,
            body,
            inputs: Vec::new(),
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
            "starling:multiaccount_page" => {
                let page = field(payload, "page")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                self.show_multiaccount_dialog(page);
            }
            "starling:multiaccount_account" => {
                let Some(key) = field(payload, "account") else {
                    return;
                };
                let page = field(payload, "page")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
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
