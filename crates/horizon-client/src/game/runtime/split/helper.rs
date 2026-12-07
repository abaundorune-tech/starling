//! One experimental background session, started explicitly from the local menu.
//!
//! The helper keeps a real game and connection, but has no window or renderer. It must never
//! outlive the leader's connection. Splitscreen and background sessions cannot run together.
use super::auth_worker::WorkerPermit;
use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};

use horizon_client::auth::AuthSession;

struct Requested {
    leader: u64,
    key: String,
    address: Option<String>,
    create: bool,
}

/// A saved profile's connection identity; offline profiles have no credentials.
struct Identity {
    name: String,
    uuid: u128,
    auth: Option<Arc<AuthSession>>,
}

/// Both identity and resources are prepared off the window thread.
struct Prepared {
    identity: Identity,
    cpu: super::super::GameCpuResources,
    gui: UiResources,
}

enum WorkerError {
    Authorization,
    Resources,
    Cancelled,
}

struct Pending {
    leader: u64,
    key: String,
    address: String,
    preparation: super::preparation::Preparation,
    session: Receiver<std::result::Result<Prepared, WorkerError>>,
}

struct Running {
    /// A running connection follows the group's shared owner, not its launch-time owner.
    leader: super::leader::Lease,
    name: String,
    uuid: u128,
    game: Box<Game<'static>>,
    options: PathBuf,
    widgets: widgets::Saved,
    clock: super::super::headless::HeadlessLoop,
    had_connection: bool,
}

/// One helper. An explicit request is consumed once; it never reconnects by itself.
#[derive(Default)]
pub(super) struct Helper {
    requested: Option<Requested>,
    pending: Option<Pending>,
    running: Option<Running>,
    failure: Option<super::super::multiaccount::Failure>,
    /// A cancelled network refresh may still be running. Never queue more workers behind it.
    worker_running: Arc<AtomicBool>,
    /// Stable and distinct from the other background sessions while this helper exists.
    seat: usize,
    owner: super::leader::Lease,
    mode: super::super::multiaccount::BotMode,
    plan: FollowPlan,
    drive_status: super::bot::DriveStatus,
}

/// The connection instance, not just its address: a reconnect to the same server is a new leader.
fn same_leader(expected: u64, current: Option<u64>) -> bool {
    current == Some(expected)
}

/// Offline names occupy a separate namespace from the legacy alphanumeric account folders.
fn options_directory(key: &str) -> Option<String> {
    if let Some(name) = key.strip_prefix("offline:") {
        return starling_account::valid_offline_name(name).then(|| format!("offline_{name}"));
    }
    (!key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| key.to_owned())
}

/// A single event-loop snapshot. Mirror mode uses the clone's own crosshair and inventory.
#[derive(Clone)]
pub(super) struct LeaderInput {
    profile: u128,
    name: String,
    playing: bool,
    keys: horizon_client::sprint::Keys,
    yaw: f32,
    pitch: f32,
    selected: usize,
    attack: bool,
    use_item: bool,
}

pub(super) fn leader_input(game: &Game<'_>) -> Option<LeaderInput> {
    use horizon_client::actions::Action;
    let remote = game.remote.as_ref()?;
    game.player.as_ref()?;
    // Keep the leader's identity while a menu is open: following must not stop just
    // because its status is being inspected. Held actions are suppressed behind screens.
    let playing = game.title.is_none() && game.screen == super::super::Screen::Playing
        && !game.screen_over_playing();
    let held = |action| playing && game.keys.held(action);
    let keys = horizon_client::sprint::Keys {
        forward: held(Action::Forward), backward: held(Action::Back),
        left: held(Action::Left), right: held(Action::Right),
        jump: held(Action::Jump), shift: held(Action::Sneak),
        sprint: held(Action::Sprint), ..Default::default()
    }.with_stick(game.pad_move().filter(|_| playing));
    Some(LeaderInput { profile: remote.profile, name: remote.profile_name.clone(), playing, keys, yaw: game.yaw, pitch: game.pitch,
        selected: game.selected, attack: playing && game.left, use_item: playing && game.right })
}

fn safe_column(game: &Game<'_>, x: i32, feet: f64, z: i32) -> bool {
    use horizon_client::collisions::SceneCollisions;
    use horizon_core::position::BlockPos;
    use horizon_world::{collision_context::CollisionContext, heightmap::HeightmapState, worldgen::terrain::TerrainBlockStates};
    if !feet.is_finite() || !game.world.chunks.contains_key(&(x >> 4, z >> 4)) { return false; }
    let y = feet.floor() as i32;
    let mut supported = false;
    let mut scene = SceneCollisions { world: &game.world, binding: game.collision, subject: None };
    for yy in (y - 2)..=(y + 1) {
        let state = game.world.block(x, yy, z);
        let block = &game.res.facts().get(state).name;
        let name = block.strip_prefix("minecraft:").unwrap_or(block);
        if game.pack.assets.properties.heightmap_state(state).has_fluid()
            || name.contains("lava") || name.contains("water") || name.contains("fire")
            || name.contains("cactus") || name.contains("magma") || name.contains("campfire")
            || name.contains("berry_bush") || name.contains("powder_snow")
            || name.contains("wither_rose") || name.contains("portal")
        { return false; }
        let Ok(shape) = game.collision.collision_shape_with_context(
            &mut scene, state, BlockPos::new(x, yy, z), &CollisionContext::empty(false),
        ) else { return false; };
        for shape_box in shape.boxes() {
            let min = shape_box.min_position();
            let max = shape_box.max_position();
            let (floor, blocked) = super::bot::column_box(feet, [min.x, yy as f64 + min.y, min.z, max.x, yy as f64 + max.y, max.z]);
            if blocked { return false; }
            supported |= floor;
        }
    }
    supported
}

#[derive(Default)]
struct FollowPlan {
    next: Option<[i32; 2]>,
    refresh: Option<Instant>,
}

/// A conservative local check; this is not pathfinding and cannot guarantee safety.
fn supported_step(game: &Game<'_>, dir: [f64; 2]) -> bool {
    let Some(player) = game.player.as_ref() else { return false };
    if !player.ground.on_ground { return false; }
    let y = player.position.y;
    for side in [-0.25, 0.0, 0.25] {
        let x = (player.position.x + dir[0] * 0.85 - dir[1] * side).floor() as i32;
        let z = (player.position.z + dir[1] * 0.85 + dir[0] * side).floor() as i32;
        if !safe_column(game, x, y, z) { return false; }
    }
    true
}

fn drive_clone(game: &mut Game<'_>, mode: super::super::multiaccount::BotMode, leader: Option<LeaderInput>, same_route: bool, plan: &mut FollowPlan) -> super::bot::DriveStatus {
    use super::super::multiaccount::BotMode;
    use horizon_client::sprint::Keys;
    use super::bot::DriveStatus;
    game.multiaccount_motion = None;
    if mode == BotMode::Stop {
        game.left = false;
        game.right = false;
        plan.next = None;
        return DriveStatus::Stopped;
    }
    if game.screen != super::super::Screen::Playing || game.title.is_some()
        || game.screen_over_playing() || game.error.is_some() || !game.clone_movement_ready()
    {
        game.multiaccount_motion = Some(Keys::default());
        game.left = false;
        game.right = false;
        return DriveStatus::WaitingClone;
    }
    // The leader must actually be tracked by this connection, not merely be on the same proxy.
    let Some(leader) = leader else {
        game.multiaccount_motion = Some(Keys::default());
        game.left = false;
        game.right = false;
        return DriveStatus::WaitingLeader;
    };
    // Name fallback is only permitted on the same explicit connection route.
    let Some(target) = game.clone_leader_position(leader.profile, if same_route { &leader.name } else { "" }) else {
        game.multiaccount_motion = Some(Keys::default());
        game.left = false;
        game.right = false;
        return DriveStatus::LeaderNotVisible;
    };
    let mut reason = DriveStatus::WaitingClone;
    let mut output = Keys::default();
    if let Some(player) = game.player.as_ref() {
        let from = [player.position.x, player.position.y, player.position.z];
        let desired = match mode {
            BotMode::Follow => {
                let y = from[1];
                let start = [from[0].floor() as i32, from[2].floor() as i32];
                let end = [target[0].floor() as i32, target[2].floor() as i32];
                let dist = (target[0] - from[0]).hypot(target[2] - from[2]);
                if !dist.is_finite() || dist > 32.0 {
                    plan.next = None; reason = DriveStatus::TooFar; None
                } else if (target[1] - from[1]).abs() > 1.0 {
                    plan.next = None; reason = DriveStatus::DifferentHeight; None
                } else if dist <= 2.5 {
                    plan.next = None; reason = DriveStatus::CloseEnough; None
                } else {
                    let now = Instant::now();
                    let reached = plan.next.is_some_and(|next| {
                        (from[0] - (next[0] as f64 + 0.5)).hypot(from[2] - (next[1] as f64 + 0.5)) < 0.30
                    });
                    if plan.refresh.is_none_or(|at| now >= at) || reached {
                        plan.next = super::bot::next_step(start, end, |p| safe_column(game, p[0], y, p[1]));
                        plan.refresh = Some(now + std::time::Duration::from_millis(350));
                    }
                    if plan.next.is_none() { reason = DriveStatus::NoPath; }
                    plan.next.and_then(|next| {
                        let dx = next[0] as f64 + 0.5 - from[0];
                        let dz = next[1] as f64 + 0.5 - from[2];
                        (dx.hypot(dz) > 0.05).then(|| ((-dx).atan2(dz).to_degrees() as f32,
                            game.pitch, Keys { forward: true, ..Default::default() }))
                    })
                }
            },
            BotMode::Mirror => Some((leader.yaw, leader.pitch, leader.keys)),
            BotMode::Stop => None,
        };
        if let Some((yaw, pitch, keys)) = desired {
            let [left, forward] = keys.direction();
            // Exact movement mirroring must allow jumping and airborne movement. Safety
            // checks remain for autonomous following; mirror is under explicit user control.
            if mode == BotMode::Mirror || super::bot::direction(yaw, left, forward).is_none_or(|dir| supported_step(game, dir)) {
                let dyaw = (yaw - game.yaw + 180.0).rem_euclid(360.0) - 180.0;
                let dpitch = pitch - game.pitch;
                game.turn_player(f64::from(dyaw) / 0.15, f64::from(dpitch) / 0.15);
                output = keys;
                reason = if mode == BotMode::Mirror {
                    if leader.playing { DriveStatus::Mirroring } else { DriveStatus::LeaderMenu }
                } else { DriveStatus::Following };
            } else { reason = DriveStatus::Blocked; }
        }
    }
    let mirror = if mode == BotMode::Mirror { Some(leader) } else { None };
    if let Some(leader) = mirror {
        game.selected = leader.selected.min(8);
        if let Some(remote) = game.remote.as_mut() {
            use horizon_client::interaction_input::Button;
            if leader.attack && !game.left { remote.input.press(Button::Attack); }
            if leader.use_item && !game.right { remote.input.press(Button::Use); }
        }
        game.left = leader.attack;
        game.right = leader.use_item;
    } else {
        game.left = false;
        game.right = false;
    }
    game.multiaccount_motion = Some(output);
    reason
}

impl Helper {
    pub(super) fn new(
        worker_running: Arc<AtomicBool>,
        seat: usize,
        owner: super::leader::Lease,
    ) -> Self {
        Self {
            worker_running,
            seat,
            owner,
            ..Default::default()
        }
    }

    pub(super) fn identity(&self) -> Option<(u128, &str)> {
        self.running.as_ref().map(|r| (r.uuid, r.name.as_str()))
    }

    pub(super) fn set_mode(&mut self, mode: super::super::multiaccount::BotMode) {
        let next = if self.running.is_some() { mode } else { Default::default() };
        if next != self.mode {
            self.plan = FollowPlan::default();
            self.with_running(|game, _, _| { game.left = false; game.right = false; });
        }
        self.mode = next;
    }

    pub(super) fn drive_status(&self) -> super::bot::DriveStatus { self.drive_status }

    pub(super) fn mode(&self) -> super::super::multiaccount::BotMode {
        self.mode
    }

    /// Run one operation in this session's own UI/input context. Window-event routing can
    /// use the same boundary as the background step without changing the leading session.
    pub(super) fn with_running<T>(
        &mut self,
        operation: impl FnOnce(
            &mut Game<'static>,
            &mut super::super::headless::HeadlessLoop,
            &mut bool,
        ) -> T,
    ) -> Option<T> {
        let running = self.running.as_mut()?;
        let _turn =
            super::turn::Turn::enter(&mut running.widgets, running.options.clone(), self.seat);
        Some(operation(
            &mut running.game,
            &mut running.clock,
            &mut running.had_connection,
        ))
    }

    /// A user choice replaces no running helper; the UI exposes Stop first.
    pub(super) fn request(&mut self, key: String, leader: u64, address: Option<String>, create: bool) {
        if self.owner.owner() != Some(leader) && !self.owner.transition(None, Some(leader)) {
            return;
        }
        self.stop();
        self.requested = Some(Requested {
            leader,
            key,
            address,
            create,
        });
    }

    pub(super) fn active(&self) -> bool {
        self.requested.is_some() || self.pending.is_some() || self.running.is_some()
    }

    /// Avoid copying a player's name every frame when the menu state has not changed.
    pub(super) fn sync_status(&self, status: &mut super::super::multiaccount::Status) {
        use super::super::multiaccount::Status;
        if let Some(running) = &self.running {
            let online = running.game.player.is_some();
            let unchanged = match &*status {
                Status::Online(name) if online => name == &running.name,
                Status::Connecting(name) if !online => name == &running.name,
                _ => false,
            };
            if !unchanged {
                *status = if online {
                    Status::Online(running.name.clone())
                } else {
                    Status::Connecting(running.name.clone())
                };
            }
        } else {
            let next = if self.pending.is_some() || self.requested.is_some() {
                Status::Preparing
            } else if let Some(reason) = self.failure {
                Status::Failed(reason)
            } else {
                Status::Idle
            };
            if *status != next {
                *status = next;
            }
        }
    }

    pub(super) fn leader_serial(host: &Game<'_>) -> Option<u64> {
        if host.integrated.is_some() || host.error.is_some() {
            return None;
        }
        super::leader::logical_serial(
            host.remote.as_ref().map(|remote| remote.session.serial()),
            matches!(
                &host.pending_entry,
                Some(super::super::PendingWorldEntry::Server {
                    cookies: Some(_), ..
                })
            ),
            host.multiaccount_transfer_serial,
        )
    }

    /// Snapshot only owned connection data. The resource host need not be the group owner;
    /// callers can later obtain this from whichever game is designated as leader.
    pub(super) fn leader_snapshot(
        game: &Game<'_>,
        need_route: bool,
    ) -> Option<super::leader::Snapshot> {
        let serial = Self::leader_serial(game)?;
        let route = need_route
            .then(|| game.server_address())
            .flatten()
            // Friend invites and transfers can have one-use routes; do not reuse them.
            .filter(|address| !address.starts_with(horizon_client::net::FRIEND))
            .map(|address| super::leader::Route {
                owner: serial,
                address: address.to_owned(),
            });
        Some(super::leader::Snapshot {
            serial,
            route,
            pack_generation: game.pack.render.generation,
            reloading: game.pack_reload.is_some() || game.pending_pack_reload,
            pack_answer: game.pack_answer(),
        })
    }

    pub(super) fn needs_route(&self) -> bool {
        self.requested.is_some() && self.pending.is_none() && self.running.is_none()
    }

    /// Verify the whole entry before a group owner transition. No member may be silently
    /// adopted from a stale connection, including a queued or in-flight request.
    pub(super) fn belongs_to(&self, leader: u64) -> bool {
        self.requested.as_ref().is_none_or(|r| r.leader == leader)
            && self.pending.as_ref().is_none_or(|p| p.leader == leader)
            && self
                .running
                .as_ref()
                .is_none_or(|r| r.leader.owner() == Some(leader))
    }

    /// Prepared data and a late authentication result belong to the old owner's route.
    /// Drop them on an explicit owner change; an already running connection stays alive.
    pub(super) fn cancel_unstarted_for_transfer(&mut self) {
        if self.requested.is_some() || self.pending.is_some() {
            self.requested = None;
            self.pending = None;
            self.failure = Some(super::super::multiaccount::Failure::LeaderChanged);
        }
    }

    /// Disconnect without dropping the game: its renderer may still own the window.
    pub(super) fn disconnect(&mut self) {
        self.requested = None;
        self.pending = None;
        if let Some(remote) = self.running.as_mut().and_then(|r| r.game.remote.as_mut()) {
            remote.session.disconnect();
        }
    }

    /// Close a socket before dropping the rest of the game. An auth worker may still finish,
    /// but losing its receiver prevents its result from starting a late connection.
    pub(super) fn stop(&mut self) {
        self.requested = None;
        self.pending = None;
        self.failure = None;
        self.mode = Default::default();
        if let Some(mut running) = self.running.take() {
            if let Some(mut remote) = running.game.remote.take() {
                remote.session.disconnect();
            }
            drop(running);
        }
        if self.seat != 0 {
            super::super::cosmetics::clear_seat(self.seat);
        }
    }

    /// Check the connection serial rather than the address. A reconnect to the same server
    /// must not revive a request or a helper belonging to the previous leader session.
    pub(super) fn cancel_if_leader_changed(&mut self, current: Option<u64>) -> bool {
        if !self.active() {
            return false;
        }
        if self
            .requested
            .as_ref()
            .is_some_and(|r| !same_leader(r.leader, current))
            || self
                .pending
                .as_ref()
                .is_some_and(|p| !same_leader(p.leader, current))
            || self
                .running
                .as_ref()
                .is_some_and(|r| r.leader.owner().is_none() || r.leader.owner() != current)
        {
            self.stop();
            return true;
        }
        false
    }

    pub(super) fn update(
        &mut self,
        host: &mut Game<'_>,
        res: &mut Option<&'static Arc<super::super::Resources>>,
        leader_for_group: Option<&super::leader::Snapshot>,
        is_group_leader: bool,
        control: Option<LeaderInput>,
        is_taken: impl Fn(u128, &str) -> bool,
    ) -> Option<Instant> {
        if self.requested.is_none() && self.pending.is_none() && self.running.is_none() {
            return None;
        }
        if self.cancel_if_leader_changed(leader_for_group.map(|leader| leader.serial)) {
            return None;
        }
        if self.needs_route()
            && let Some(leader) = leader_for_group
            && !leader.compatible(
                host.pack.render.generation,
                host.pack_reload.is_some() || host.pending_pack_reload,
            )
        {
            self.requested = None;
            self.failure = Some(super::super::multiaccount::Failure::ResourcesChanged);
            return None;
        }
        if self.needs_route()
            && let Some(leader) = leader_for_group
            && let Some(requested) = self.requested.take()
        {
            let leader = leader.serial;
            let Some(address) = super::leader::selected_route(
                requested.address.as_deref(),
                leader_for_group.and_then(|snapshot| snapshot.route()),
            ) else {
                self.failure = Some(super::super::multiaccount::Failure::UnsupportedRoute);
                return None;
            };
            let key = requested.key;
            let create = requested.create;
            if host.settings.file.bool("verificationMode") {
                self.failure = Some(super::super::multiaccount::Failure::VerificationEnabled);
                return None;
            }
            let active_key = horizon_client::accounts::player_key();
            if active_key.as_deref() == Some(key.as_str()) {
                log::warn!("Starling: helper cannot use the leader's account");
                self.failure = Some(super::super::multiaccount::Failure::Connection);
                return None;
            }
            let Some(permit) = WorkerPermit::acquire(&self.worker_running) else {
                // Other authorizations (even a cancelled one) may still be finishing. Queue
                // this account rather than treating the number of workers as an account limit.
                self.requested = Some(Requested {
                    leader,
                    key,
                    address: Some(address),
                    create,
                });
                return Some(Instant::now() + Duration::from_millis(100));
            };
            let worker_key = key.clone();
            let root = horizon_assets::resource_source::ResourceRoot::new(
                host.options.resources.clone(),
                super::super::packs::cache_dir(),
                host.pack.source.clone(),
            );
            let source = host.pack.source.clone();
            let splashes = host.gui.splashes.clone();
            let preparation = super::preparation::Preparation::new(host.pack.render.generation);
            let worker_cancel = preparation.cancellation();
            let (send, session) = mpsc::channel();
            let worker = std::thread::Builder::new()
                .name("starling-helper-prepare".into())
                .spawn(move || {
                    let _permit = permit;
                    let prepare = || {
                        if worker_cancel.load(Ordering::Acquire) {
                            return Err(WorkerError::Cancelled);
                        }
                        if create {
                            let name = worker_key.strip_prefix("offline:").ok_or(WorkerError::Authorization)?;
                            horizon_client::accounts::save_offline_helper(name, &|| worker_cancel.load(Ordering::Acquire))
                                .map_err(|_| WorkerError::Authorization)?;
                        }
                        let player = horizon_client::accounts::profiles()
                            .players()
                            .into_iter()
                            .find(|player| player.key() == worker_key)
                            .ok_or(WorkerError::Authorization)?;
                        let identity = match player {
                            starling_account::Player::Offline(name)
                                if starling_account::valid_offline_name(&name) =>
                            {
                                Identity {
                                    uuid: horizon_protocol::crypto::offline_uuid(&name),
                                    name,
                                    auth: None,
                                }
                            }
                            starling_account::Player::Offline(_) => {
                                return Err(WorkerError::Authorization);
                            }
                            starling_account::Player::Account(_) => {
                                let auth = horizon_client::accounts::session_for_account(&worker_key)
                                    .map_err(|_| WorkerError::Authorization)?;
                                Identity {
                                    name: auth.name.clone(),
                                    uuid: auth.uuid,
                                    auth: Some(auth),
                                }
                            }
                        };
                        if worker_cancel.load(Ordering::Acquire) {
                            return Err(WorkerError::Cancelled);
                        }
                        let mut gui =
                            UiResources::load(&source).map_err(|_| WorkerError::Resources)?;
                        gui.splashes = splashes;
                        if worker_cancel.load(Ordering::Acquire) {
                            return Err(WorkerError::Cancelled);
                        }
                        let cpu = super::super::GameCpuResources::load(&root, None)
                            .map_err(|_| WorkerError::Resources)?;
                        if worker_cancel.load(Ordering::Acquire) {
                            return Err(WorkerError::Cancelled);
                        }
                        Ok(Prepared { identity, cpu, gui })
                    };
                    let _ = send.send(prepare());
                });
            if worker.is_err() {
                self.failure = Some(super::super::multiaccount::Failure::Authorization);
                return None;
            }
            self.pending = Some(Pending {
                leader,
                key,
                address,
                preparation,
                session,
            });
        }
        // A route from a different connection must never be reused for this group. This also
        // rejects one-use friend invites. Fail closed rather than leaving the menu preparing.
        if self.requested.is_some() && leader_for_group.is_some() {
            self.requested = None;
            self.failure = Some(super::super::multiaccount::Failure::UnsupportedRoute);
        }
        if let Some(pending) = &self.pending {
            match pending.session.try_recv() {
                Ok(result) => {
                    let pending = self.pending.take().expect("pending session");
                    match result {
                        Ok(_)
                            if !pending.preparation.compatible(
                                host.pack.render.generation,
                                host.pack_reload.is_some() || host.pending_pack_reload,
                            ) || leader_for_group.is_none_or(|leader| {
                                !leader.compatible(
                                    host.pack.render.generation,
                                    host.pack_reload.is_some() || host.pending_pack_reload,
                                )
                            }) =>
                        {
                            // Never combine old prepared models with a newly loaded pack.
                            self.failure =
                                Some(super::super::multiaccount::Failure::ResourcesChanged);
                        }
                        Ok(prepared)
                            if is_taken(prepared.identity.uuid, &prepared.identity.name) =>
                        {
                            self.failure = Some(super::super::multiaccount::Failure::Duplicate);
                        }
                        Ok(prepared) => {
                            match Self::start(
                                host,
                                res,
                                pending.leader,
                                self.owner.clone(),
                                &pending.key,
                                self.seat,
                                &pending.address,
                                prepared,
                            ) {
                                Ok(running) => self.running = Some(running),
                                Err(e) => {
                                    super::super::cosmetics::clear_seat(self.seat);
                                    self.failure =
                                        Some(super::super::multiaccount::Failure::Connection);
                                    log::warn!("Starling: helper could not start: {e}");
                                }
                            }
                        }
                        Err(WorkerError::Resources) => {
                            self.failure = Some(super::super::multiaccount::Failure::Resources);
                            log::warn!("Starling: helper resources could not be prepared");
                        }
                        Err(WorkerError::Authorization | WorkerError::Cancelled) => {
                            // Authentication errors can contain credentials: keep only a category.
                            self.failure = Some(super::super::multiaccount::Failure::Authorization);
                            log::warn!("Starling: helper account authorization failed");
                        }
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.failure = Some(super::super::multiaccount::Failure::Authorization);
                    log::warn!("Starling: helper account worker stopped");
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.running.is_some() {
            let mode = self.mode;
            let mut plan = std::mem::take(&mut self.plan);
            let mut drive_status = super::bot::DriveStatus::Stopped;
            let result = self.with_running(|game, clock, had_connection| {
                let same_route = leader_for_group.is_some_and(|leader| super::leader::same_route(leader.route(), game.server_address()));
                drive_status = drive_clone(game, if is_group_leader { super::super::multiaccount::BotMode::Stop } else { mode }, control, same_route, &mut plan);
                if !is_group_leader
                    && leader_for_group
                        .filter(|leader| {
                            super::leader::same_route(leader.route(), game.server_address())
                        })
                        .and_then(|leader| leader.pack_answer)
                        .is_some_and(|yes| {
                            game.pack_prompt_open() && game.answer_pack_prompt(yes).is_err()
                        })
                {
                    log::warn!("Starling: helper could not answer the server resource pack prompt");
                }
                let next = clock.step(Instant::now(), |event_loop| game.idle(event_loop));
                *had_connection |= game.remote.is_some();
                let failed_screen = game.title.as_ref().is_some_and(|title| {
                    matches!(
                        &title.mode,
                        horizon_client::title::Mode::Multiplayer(
                            horizon_client::multiplayer::Screen::Disconnected { .. }
                        ) | horizon_client::title::Mode::Error { .. }
                    )
                });
                let finished = !super::leader::session_alive(
                    game.remote.is_some(),
                    game.pending_entry.is_some(),
                    game.error.is_some() || failed_screen,
                    next.is_none(),
                    *had_connection,
                );
                (next, finished)
            });
            self.plan = plan;
            self.drive_status = drive_status;
            if let Some((next, finished)) = result {
                if finished {
                    self.stop();
                    self.failure = Some(super::super::multiaccount::Failure::Connection);
                    return None;
                }
                return next;
            }
        }
        self.pending
            .as_ref()
            .map(|_| Instant::now() + Duration::from_millis(100))
    }

    #[inline(never)]
    fn start(
        host: &mut Game<'_>,
        res: &mut Option<&'static Arc<super::super::Resources>>,
        leader: u64,
        owner: super::leader::Lease,
        key: &str,
        seat: usize,
        address: &str,
        prepared: Prepared,
    ) -> Result<Running> {
        let Prepared { identity, cpu, gui } = prepared;
        if owner.owner() != Some(leader) {
            return Err("the helper group owner changed".into());
        }
        if host
            .auth()
            .is_some_and(|a| a.uuid == identity.uuid || a.name.eq_ignore_ascii_case(&identity.name))
            || host.options.player_name().eq_ignore_ascii_case(&identity.name)
        {
            return Err("helper account is already the leader".into());
        }
        if host.server_address() == Some(address)
            && host
            .remote_online_names()
            .unwrap_or_default()
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&identity.name))
        {
            return Err("helper account is already on the server".into());
        }
        if host.settings.file.bool("verificationMode") {
            return Err("packet verification is not supported by the background helper".into());
        }
        if res.is_none() {
            *res = Some(Box::leak(Box::new(host.res.clone())));
        }
        let shared = (*res).ok_or("no resources")?;
        // Even malformed local profile data must not escape the background options folder.
        let directory = options_directory(key).ok_or("invalid account key")?;
        let options_file = std::env::current_dir()?
            .join("splitscreen/.background")
            .join(directory)
            .join("options.txt");
        std::fs::create_dir_all(options_file.parent().ok_or("bad options path")?)?;
        let mut options = host.options.clone();
        options.world = None;
        options.server = None;
        options.player_name = Some(identity.name.clone());
        options.frames = None;
        options.world_frames = None;
        options.screenshot_after = None;
        options.timeout = None;
        options.report = None;
        options.control = None;
        options.benchmark = None;
        options.split_guest = true;
        options.paced_by_split = true;
        options.offscreen = true;
        options.headless = true;
        options.no_pause = true;
        let mut settings = host.settings.clone();
        settings.extras.agent_control = false;
        settings.extras.auto_reconnect = false;
        settings.render_distance = settings.render_distance.min(4);
        // start_game reapplies a launch override after receiving settings. Without replacing
        // that override, a leader started with --distance would undo this helper's cap.
        options.distance_override = Some(settings.render_distance);
        let pack = host.pack.clone();
        let audio = horizon_client::audio::Audio::silent(&host.pack.source);
        let vanilla_root = host.vanilla_root();
        let mut helper_widgets = widgets::Saved::default();
        // A prior splitscreen player may have left an authenticated service session in
        // this seat; a new account must start with a fresh cosmetics context.
        super::super::cosmetics::clear_seat(seat);
        let mut game = {
            let _turn = super::turn::Turn::enter(&mut helper_widgets, options_file.clone(), seat);
            let game = start_game(
                shared,
                pack,
                gui,
                options,
                None,
                audio,
                vanilla_root,
                Instant::now(),
                None,
                Some(settings),
                Some(cpu),
                Vec::new(),
                None,
            )?
            .ok_or("background game did not start")?;
            let mut game = Box::new(game);
            game.split_auth = identity.auth.clone();
            game.split_account_key = Some(key.to_owned());
            game.keyboard_mouse = false;
            game.pad.feed = Some(horizon_client::gamepad::PadState::default());
            game.set_screen(super::super::Screen::Playing);
            // The initial pack was cloned from the host. Rebuild without its server-only
            // layers before this independent connection applies its own server packs.
            if !host.server_packs.active.is_empty() {
                game.reload_packs();
            }
            game.connect_server(address, &identity.name)?;
            game
        };
        let now = Instant::now();
        game.previous = now;
        // A connection can already exist before the first headless step. Remember it now:
        // if that step observes a disconnect, it must not look like a still-pending login.
        let had_connection = game.remote.is_some();
        Ok(Running {
            leader: owner,
            name: identity.name,
            uuid: identity.uuid,
            game,
            options: options_file,
            widgets: helper_widgets,
            clock: super::super::headless::HeadlessLoop::new(now),
            had_connection,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_options_paths_are_safe_and_keep_existing_online_folders() {
        assert_eq!(options_directory("abc123").as_deref(), Some("abc123"));
        assert_eq!(options_directory("offline:Guest_2").as_deref(), Some("offline_Guest_2"));
        for key in [
            "", "../x", "offline:../x", "offline:", "offline:x/y", "offline:x\\y",
            "offline:abcdefghijklmnopq", "offline_Guest_2",
        ] {
            assert_eq!(options_directory(key), None, "{key}");
        }
    }

    #[test]
    fn helper_stops_for_a_lost_or_replaced_leader_even_at_the_same_server() {
        assert!(same_leader(42, Some(42)));
        assert!(!same_leader(42, None));
        assert!(!same_leader(42, Some(43)));
    }
    #[test]
    fn request_and_stop_update_menu_status_without_starting_a_connection() {
        use super::super::super::multiaccount::Status;
        let mut helper = Helper::default();
        let mut status = Status::Failed(super::super::super::multiaccount::Failure::Connection);
        helper.request("another".into(), 42, None, false);
        helper.sync_status(&mut status);
        assert_eq!(status, Status::Preparing);
        assert!(helper.active());
        helper.stop();
        helper.sync_status(&mut status);
        assert_eq!(status, Status::Idle);
        assert!(!helper.active());
    }

    #[test]
    fn leader_loss_or_reconnect_cancels_a_request_before_auth_starts() {
        for replacement in [None, Some(43)] {
            let mut helper = Helper::default();
            helper.request("another".into(), 42, None, false);
            assert!(!helper.cancel_if_leader_changed(Some(42)));
            assert!(helper.cancel_if_leader_changed(replacement));
            assert!(!helper.active());
        }
    }

    #[test]
    fn leader_loss_discards_an_authorization_result_even_if_it_arrives_late() {
        for replacement in [None, Some(43)] {
            let (sender, session) = mpsc::channel();
            let mut helper = Helper {
                pending: Some(Pending {
                    leader: 42,
                    key: "another".into(),
                    address: "server".into(),
                    preparation: super::super::preparation::Preparation::new(1),
                    session,
                }),
                ..Default::default()
            };
            assert!(!helper.cancel_if_leader_changed(Some(42)));
            assert!(helper.cancel_if_leader_changed(replacement));
            assert!(sender.send(Err(WorkerError::Authorization)).is_err());
            assert!(!helper.active());
        }
    }

    #[test]
    fn owner_transfer_cancels_in_flight_authorization_before_rebinding() {
        use super::super::super::multiaccount::{Failure, Status};
        let (sender, session) = mpsc::channel();
        let preparation = super::super::preparation::Preparation::new(1);
        let cancelled = preparation.cancellation();
        let owner = super::super::leader::Lease::default();
        assert!(owner.transition(None, Some(42)));
        let mut helper = Helper {
            pending: Some(Pending {
                leader: 42,
                key: "another".into(),
                address: "server".into(),
                preparation,
                session,
            }),
            owner: owner.clone(),
            ..Default::default()
        };
        assert!(helper.belongs_to(42));
        assert!(!helper.belongs_to(43));
        helper.cancel_unstarted_for_transfer();
        assert!(cancelled.load(Ordering::Acquire));
        assert!(sender.send(Err(WorkerError::Authorization)).is_err());
        assert!(owner.transition(Some(42), Some(43)));
        assert!(!helper.active());
        let mut status = Status::Idle;
        helper.sync_status(&mut status);
        assert_eq!(status, Status::Failed(Failure::LeaderChanged));
        helper.request("another".into(), 43, None, false);
        assert!(helper.active());
    }

    #[test]
    fn stopping_discards_pending_authorization_and_prevents_late_start() {
        let (sender, session) = mpsc::channel();
        let preparation = super::super::preparation::Preparation::new(1);
        let cancelled = preparation.cancellation();
        let mut helper = Helper {
            requested: Some(Requested {
                leader: 42,
                key: "another".into(),
                address: None,
                create: false,
            }),
            pending: Some(Pending {
                leader: 42,
                key: "another".into(),
                address: "server".into(),
                preparation,
                session,
            }),
            running: None,
            failure: None,
            worker_running: Arc::new(AtomicBool::new(false)),
            seat: 1,
            owner: super::super::leader::Lease::default(),
            mode: Default::default(),
            plan: Default::default(),
            drive_status: Default::default(),
        };
        helper.stop();
        assert!(cancelled.load(Ordering::Acquire));
        assert!(sender.send(Err(WorkerError::Authorization)).is_err());
        assert!(helper.requested.is_none());
        assert!(helper.pending.is_none());
        assert!(helper.running.is_none());
    }
}
