//! Per-leader management of separately authenticated gameplay sessions.
//!
//! A prepared identity is not an online session. The disposable Android
//! integration still needs a global-state audit before it can be released.
use super::multiaccount_state::{Command, Failure, State, Status};
use std::{collections::{BTreeMap, VecDeque}, time::{Duration, Instant}};
use sunrise_client::multiaccount_authorize::{Authorizer, Error as AuthError, Identity, Pending};

const MAX_HELPERS: usize = 16;
const PREPARATION_POLL: Duration = Duration::from_millis(100);

/// A real, independently owned game/connection, not an authorization result.
pub(in crate::game) trait Session {
    /// Run at most one due nonblocking turn. None means the connection ended.
    fn step(&mut self, now: Instant) -> Option<Instant>;
    /// False while its resource worker is still preparing the game.
    fn ready(&self) -> bool;
    fn online(&self) -> bool;
    fn visible(&self) -> bool;
    fn send(&mut self, message: &str);
    fn bot(&mut self, command: super::multiaccount_baritone::Command);
    fn take_reports(&mut self) -> Vec<sunrise_client::text::Text>;
    fn snapshot(&mut self) -> Option<super::multiaccount_state::AccountSnapshot>;
    fn following(&self) -> bool;
    fn valid_target(&mut self, session: Option<u64>, uuid: u128, name: &str) -> bool;
    fn follow(&mut self, target: Option<(u128, String)>);
    fn mirror_session(&self, source_uuid: u128) -> Option<u64>;
    fn mirror(&mut self, target_session: u64, movement: Option<super::multiaccount_mirror::Movement>) -> bool;
    /// Close the socket and release the game without saving the leader's state.
    fn disconnect(&mut self);
}

/// Creating the game must use its own identity, options, UI and resource scope.
/// A failure must not leave a live session or alter the window player's account.
pub(in crate::game) trait Factory {
    type Session: Session;
    fn start(&mut self, key: &str, identity: Identity, address: &str) -> Result<Self::Session, Failure>;
}

/// Snapshot of the window connection and resource generation for this turn.
pub(in crate::game) struct Context<'a> {
    pub leader: Option<u64>,
    pub route: Option<&'a str>,
    pub generation: u64,
    /// Identity of the currently published render/resource bundle, not its
    /// numeric generation alone (different bundles can reuse a counter).
    pub pack_identity: usize,
    pub reloading: bool,
    pub active_key: Option<&'a str>,
    pub active_uuid: Option<u128>,
    pub active_name: &'a str,
    /// The original process host remains a member after leadership changes.
    pub host_key: Option<&'a str>,
    pub host_uuid: Option<u128>,
    pub host_name: &'a str,
    pub source_uuid: Option<u128>,
    pub source_serial: Option<u64>,
    pub movement: Option<super::multiaccount_mirror::Movement>,
}

enum Entry<S: Session> {
    Queued { leader: u64, generation: u64, pack_identity: usize, address: String, create: bool },
    Preparing { pending: Pending, pack_identity: usize, address: String },
    Running { session: S, name: String, uuid: u128, generation: u64, pack_identity: usize },
}

/// Owns the one-at-a-time authorizer and all live helper connections.
pub(in crate::game) struct Manager<S: Session> {
    leader: Option<u64>,
    authorizer: Authorizer,
    entries: BTreeMap<String, Entry<S>>,
    snapshot_at: Option<Instant>,
    mirrors: BTreeMap<String, (u128, u64, u64)>,
}
impl<S: Session> Default for Manager<S> {
    fn default() -> Self {
        Self { leader: None, authorizer: Authorizer::default(), entries: BTreeMap::new(), snapshot_at: None, mirrors: BTreeMap::new() }
    }
}

fn route(address: Option<&str>) -> Option<String> {
    let address = address?.trim();
    (!address.is_empty()
        && address.len() <= 255
        && !address.chars().any(char::is_whitespace)
        && !address.chars().any(char::is_control)
        && !address.starts_with(sunrise_client::net::FRIEND)
        && sunrise_protocol::servers::parse_address(address).is_some())
        .then(|| address.to_owned())
}

impl<S: Session> Manager<S> {
    /// Borrow a running session only on the event-loop thread.
    pub(in crate::game) fn with_session<T>(&mut self, key: &str, f: impl FnOnce(&mut S) -> T) -> Option<T> {
        match self.entries.get_mut(key)? {
            Entry::Running { session, .. } => Some(f(session)),
            _ => None,
        }
    }

    pub(in crate::game) fn clear_mirrors(&mut self) {
        let keys: Vec<_> = self.mirrors.keys().cloned().collect();
        for key in keys { self.stop_mirror(&key); }
    }

    /// Transfer the binding without reconnecting live sessions. Authorizations
    /// created for the former leader are cancelled rather than re-parented.
    pub(in crate::game) fn transfer_leader(&mut self, expected: u64, next: u64, state: &mut State) -> bool {
        if self.leader != Some(expected) { return false; }
        if expected == next { return true; }
        self.clear_mirrors();
        let pending: Vec<_> = self.entries.iter().filter_map(|(key, entry)|
            (!matches!(entry, Entry::Running { .. })).then(|| key.clone())
        ).collect();
        for key in pending {
            self.stop(&key, state);
            state.status.insert(key, Status::Failed(Failure::LeaderChanged));
        }
        self.leader = Some(next);
        true
    }
    fn stop(&mut self, key: &str, state: &mut State) {
        self.mirrors.remove(key);
        if let Some(Entry::Running { mut session, .. }) = self.entries.remove(key) {
            session.disconnect();
        }
        // Removing a Preparing entry also cancels a still-running auth worker.
        state.status.remove(key);
        state.snapshots.remove(key);
        state.movement_modes.remove(key);
        state.follow_targets.remove(key);
        state.failure_details.remove(key);
    }

    pub(in crate::game) fn leader_serial(&self) -> Option<u64> { self.leader }

    pub(in crate::game) fn has_entries(&self) -> bool { !self.entries.is_empty() }

    pub(in crate::game) fn stop_all(&mut self, state: &mut State) {
        let keys: Vec<_> = self.entries.keys().cloned().collect();
        for key in keys { self.stop(&key, state); }
    }

    /// End all helper sockets before the window or its surface is destroyed.
    pub(in crate::game) fn shutdown(&mut self, state: &mut State) {
        self.stop_all(state);
        // The leader selection, camera, pending picker, errors and queued UI
        // actions all belong to this connection. Never expose them on resume.
        *state = State::default();
        self.mirrors.clear();
        self.leader = None;
        self.snapshot_at = None;
    }

    fn queue(&mut self, state: &mut State, ctx: &Context<'_>, key: String, leader: u64,
             address: Option<String>, create: bool) {
        if ctx.leader != Some(leader) || key.is_empty() || key.len() > 256
            || self.entries.contains_key(&key) { return; }
        if ctx.active_key == Some(key.as_str()) || ctx.host_key == Some(key.as_str()) {
            state.status.insert(key, Status::Failed(Failure::Duplicate));
            return;
        }
        if create {
            let name = key.strip_prefix("offline:").unwrap_or("");
            if !starling_account::OFFLINE || !starling_account::valid_offline_name(name) {
                state.status.insert(key, Status::Failed(Failure::Authorization));
                return;
            }
            if ctx.active_name.eq_ignore_ascii_case(name) || ctx.host_name.eq_ignore_ascii_case(name)
                || sunrise_client::accounts::profiles().players().iter()
                    .any(|player| player.name().eq_ignore_ascii_case(name))
            {
                state.status.insert(key, Status::Failed(Failure::Duplicate));
                return;
            }
        }
        if self.entries.len() >= MAX_HELPERS || ctx.reloading {
            state.status.insert(key, Status::Failed(Failure::ResourcesChanged));
            return;
        }
        let Some(address) = route(address.as_deref().or(ctx.route)) else {
            state.status.insert(key, Status::Failed(Failure::UnsupportedRoute));
            return;
        };
        state.status.insert(key.clone(), Status::Preparing);
        self.entries.insert(key, Entry::Queued { leader, generation: ctx.generation, pack_identity: ctx.pack_identity, address, create });
    }

    fn stop_mirror(&mut self, key: &str) {
        if let Some((_, _, target)) = self.mirrors.remove(key)
            && let Some(Entry::Running { session, .. }) = self.entries.get_mut(key)
        { session.mirror(target, None); }
    }

    fn toggle_mirror(&mut self, key: &str, uuid: u128, serial: u64, ctx: &Context<'_>) {
        if self.mirrors.contains_key(key) { self.stop_mirror(key); return; }
        if ctx.source_uuid != Some(uuid) || ctx.leader != Some(serial) { return; }
        let Some(source_serial) = ctx.source_serial else { return; };
        let Some(Entry::Running { session, .. }) = self.entries.get_mut(key) else { return; };
        if !session.online() || session.visible() { return; }
        session.follow(None);
        if let Some(target) = session.mirror_session(uuid) {
            self.mirrors.insert(key.to_owned(), (uuid, source_serial, target));
        }
    }

    /// Processes only session commands. The caller retains other commands for
    /// the movement and renderer owners; nothing silently treats them as done.
    pub(in crate::game) fn tick<F: Factory<Session = S>>(
        &mut self, state: &mut State, ctx: &Context<'_>, factory: &mut F, now: Instant,
    ) -> Option<Instant> {
        if self.leader != ctx.leader {
            self.stop_all(state);
            state.status.clear();
            state.snapshots.clear();
            state.movement_modes.clear();
            state.follow_targets.clear();
            state.commands.retain(|command| command.belongs_to(ctx.leader));
            self.leader = ctx.leader;
        }
        let Some(current) = ctx.leader else { return None; };
        // A running helper must not consume commands or keep ticking against a
        // resource generation that the visible game has already replaced.
        let stale: Vec<_> = self.entries.iter().filter_map(|(key, entry)| match entry {
            Entry::Running { generation, pack_identity, .. }
                if ctx.reloading || *generation != ctx.generation || *pack_identity != ctx.pack_identity
                => Some(key.clone()),
            _ => None,
        }).collect();
        for key in stale {
            self.stop(&key, state);
            state.status.insert(key, Status::Failed(Failure::ResourcesChanged));
        }
        let mut remaining = VecDeque::new();
        while let Some(command) = state.commands.pop_front() {
            if !command.belongs_to(Some(current)) { continue; }
            match command {
                Command::Start { key, leader, address } => self.queue(state, ctx, key, leader, address, false),
                Command::Create { name, leader, address } => {
                    if starling_account::valid_offline_name(&name) {
                        self.queue(state, ctx, format!("offline:{name}"), leader, address, true);
                    }
                }
                Command::Stop { key, .. } => {
                    if state.leader_key.as_deref() != Some(key.as_str()) { self.stop(&key, state); }
                }
                Command::StopAll { .. } => self.stop_all(state),
                Command::Send { key, message, .. } => {
                    if let Some(Entry::Running { session, .. }) = self.entries.get_mut(&key)
                        && session.online()
                        && !message.is_empty()
                        && message.len() <= 1024
                        && !message.chars().any(char::is_control)
                    { session.send(&message); }
                }
                Command::Bot { key, command, .. } => {
                    if let super::multiaccount_baritone::Command::MirrorTarget { uuid } = command {
                        self.toggle_mirror(&key, uuid, current, ctx);
                    } else {
                        if matches!(command, super::multiaccount_baritone::Command::Stop) {
                            self.stop_mirror(&key);
                        }
                        if let Some(Entry::Running { session, .. }) = self.entries.get_mut(&key)
                            && session.online()
                        { session.bot(command); }
                    }
                }
                Command::SelectFollowTarget { key, target, .. } => {
                    if let Some(Entry::Running { session, .. }) = self.entries.get_mut(&key)
                        && session.online()
                        && session.valid_target(Some(target.clone_session), target.uuid, &target.name)
                    {
                        if session.following() { session.follow(Some((target.uuid, target.name.clone()))); }
                        state.follow_targets.insert(key, target);
                    }
                }
                Command::ToggleMovement { key, requested: super::multiaccount_movement::Mode::Mirror, uuid, .. } => {
                    self.toggle_mirror(&key, uuid, current, ctx);
                }
                Command::ToggleMovement { key, requested: super::multiaccount_movement::Mode::Follow, uuid, name, target_session, .. } => {
                    self.stop_mirror(&key);
                    if let Some(Entry::Running { session, .. }) = self.entries.get_mut(&key)
                        && session.online()
                    {
                        if session.following() { session.follow(None); }
                        else if session.valid_target(target_session, uuid, &name) { session.follow(Some((uuid, name))); }
                    }
                }
                other => remaining.push_back(other),
            }
        }
        state.commands = remaining;
        // A mirror lease is tied to both connections. Missing/inactive source
        // samples are sent as neutral input; a replaced session ends the lease.
        let bindings: Vec<_> = self.mirrors.iter().map(|(key, value)| (key.clone(), *value)).collect();
        for (key, (source_uuid, source_serial, target_serial)) in bindings {
            let valid = match self.entries.get_mut(&key) {
                Some(Entry::Running { session, .. }) if session.online()
                    && super::multiaccount_mirror::same_sessions(
                        (source_uuid, source_serial), target_serial,
                        ctx.source_uuid.zip(ctx.source_serial), session.mirror_session(source_uuid),
                        session.visible(),
                    ) => session.mirror(target_serial, Some(ctx.movement.unwrap_or_default())),
                _ => false,
            };
            if !valid { self.stop_mirror(&key); }
        }
        let mut wake = None::<Instant>;
        let selected = state.dashboard_key.clone();
        state.snapshots.retain(|key, _| selected.as_deref() == Some(key.as_str()));
        let update_snapshot = self.snapshot_at.is_none_or(|at| now.saturating_duration_since(at) >= Duration::from_secs(1));
        if update_snapshot { self.snapshot_at = Some(now); }
        let keys: Vec<_> = self.entries.keys().cloned().collect();
        for key in keys {
            let Some(entry) = self.entries.remove(&key) else { continue; };
            let (next, at) = match entry {
                Entry::Queued { leader, generation, pack_identity, address, create } => {
                    if ctx.reloading || generation != ctx.generation || pack_identity != ctx.pack_identity || ctx.leader != Some(leader) {
                        state.status.insert(key.clone(), Status::Failed(Failure::ResourcesChanged));
                        (None, None)
                    } else {
                        match self.authorizer.start(key.clone(), ctx.active_key, create, leader, generation) {
                            Ok(pending) => (Some(Entry::Preparing { pending, pack_identity, address }), Some(now + PREPARATION_POLL)),
                            Err(AuthError::Busy) => (Some(Entry::Queued { leader, generation, pack_identity, address, create }), Some(now + PREPARATION_POLL)),
                            Err(_) => { state.status.insert(key.clone(), Status::Failed(Failure::Authorization)); (None, None) }
                        }
                    }
                }
                Entry::Preparing { pending, pack_identity, address } => {
                    if ctx.reloading || pending.resource_generation != ctx.generation || pack_identity != ctx.pack_identity || ctx.leader != Some(pending.leader_serial) {
                        state.status.insert(key.clone(), Status::Failed(Failure::ResourcesChanged));
                        (None, None)
                    } else {
                        match pending.poll() {
                            Ok(None) => (Some(Entry::Preparing { pending, pack_identity, address }), Some(now + PREPARATION_POLL)),
                            Err(_) => { state.status.insert(key.clone(), Status::Failed(Failure::Authorization)); (None, None) }
                            Ok(Some(identity)) => {
                                let duplicate = ctx.active_uuid == Some(identity.uuid)
                                    || ctx.host_uuid == Some(identity.uuid)
                                    || ctx.host_name.eq_ignore_ascii_case(&identity.name)
                                    || ctx.active_name.eq_ignore_ascii_case(&identity.name)
                                    || self.entries.values().any(|e| matches!(e,
                                        Entry::Running { uuid, name, .. } if *uuid == identity.uuid || name.eq_ignore_ascii_case(&identity.name)));
                                if duplicate {
                                    state.status.insert(key.clone(), Status::Failed(Failure::Duplicate));
                                    (None, None)
                                } else {
                                    let name = identity.name.clone();
                                    let uuid = identity.uuid;
                                    match factory.start(&key, identity, &address) {
                                        Ok(session) => {
                                            state.status.insert(key.clone(), Status::Connecting(name.clone()));
                                            (Some(Entry::Running { session, name, uuid, generation: ctx.generation, pack_identity }), Some(now))
                                        }
                                        Err(reason) => { state.status.insert(key.clone(), Status::Failed(reason)); (None, None) }
                                    }
                                }
                            }
                        }
                    }
                }
                Entry::Running { mut session, name, uuid, generation, pack_identity } => {
                    match session.step(now) {
                        Some(at) => {
                            for report in session.take_reports() {
                                if state.reports.len() < 64 {
                                    state.reports.push_back(sunrise_client::text::Text::translate(
                                        "starling.baritone.report_from",
                                        &[sunrise_client::text::Text::literal(name.clone()), report],
                                    ));
                                }
                            }
                            let status = if session.online() { Status::Online(name.clone()) }
                                else if session.ready() { Status::Connecting(name.clone()) }
                                else { Status::Preparing };
                            if session.online() {
                                state.movement_modes.insert(key.clone(), if self.mirrors.contains_key(&key) {
                                    super::multiaccount_movement::Mode::Mirror
                                } else if session.following() {
                                    super::multiaccount_movement::Mode::Follow
                                } else { super::multiaccount_movement::Mode::Off });
                                if selected.as_deref() == Some(key.as_str()) && (update_snapshot || !state.snapshots.contains_key(&key)) {
                                    if let Some(snapshot) = session.snapshot() { state.snapshots.insert(key.clone(), snapshot); }
                                    else { state.snapshots.remove(&key); }
                                }
                            } else {
                                state.snapshots.remove(&key);
                                state.follow_targets.remove(&key);
                                state.movement_modes.remove(&key);
                            }
                            state.status.insert(key.clone(), status);
                            (Some(Entry::Running { session, name, uuid, generation, pack_identity }), Some(at))
                        }
                        None => {
                            self.mirrors.remove(&key);
                            session.disconnect();
                            state.status.insert(key.clone(), Status::Failed(Failure::Connection));
                            state.snapshots.remove(&key);
                            state.movement_modes.remove(&key);
                            state.follow_targets.remove(&key);
                            (None, None)
                        }
                    }
                }
            };
            if let Some(entry) = next { self.entries.insert(key, entry); }
            if let Some(at) = at {
                let at = at.max(now + Duration::from_millis(1));
                wake = Some(wake.map_or(at, |previous| previous.min(at)));
            }
        }
        wake
    }
}

impl<S: Session> Drop for Manager<S> {
    fn drop(&mut self) {
        for entry in self.entries.values_mut() {
            if let Entry::Running { session, .. } = entry { session.disconnect(); }
        }
    }
}
