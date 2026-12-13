//! Construction and nonblocking driving of a real, separate headless game.
//!
//! This experimental factory is driven by the visible event loop. The disposable
//! build must not be distributed: global hook isolation, server-pack handling,
//! leadership transfer and lifecycle safety remain incomplete.
use super::{
    headless::BackgroundStepper,
    multiaccount_manager::{Factory, Session},
    multiaccount_state::Failure,
    multiaccount_turn::{options_directory, Turn},
    resource_loader::GameCpuResources,
    resource_tables_client::{ClientPackResources, ClientResources, UiResources},
};
use crate::game::ClientGame;
use std::{
    cell::RefCell,
    collections::BTreeSet,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, OnceLock, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, TryRecvError}},
    time::{Duration, Instant},
};
use sunrise_client::{multiaccount_authorize::Identity, settings::Settings, widgets};
use sunrise_gameplay_common::game::{integrated_link, launch_options::Options, PackResources, Resources};

const POLL: Duration = Duration::from_millis(100);

/// Owned by the event-loop integration, shared by all factories on that loop.
#[derive(Default, Clone)]
pub(in crate::game) struct Seats(Rc<RefCell<BTreeSet<usize>>>);
struct Seat { number: usize, pool: Seats }
impl Seats {
    fn acquire(&self) -> Option<Seat> {
        let mut used = self.0.borrow_mut();
        let number = (1..=16).find(|n| !used.contains(n)
            && !sunrise_client_lib::net::helper_network_seat_busy(*n))?;
        // Repeat the reset after a former owner's detached reader has finished,
        // immediately before handing its seat to the next account.
        sunrise_hooks::engine::release_seat(number);
        used.insert(number);
        Some(Seat { number, pool: self.clone() })
    }
}
impl Drop for Seat {
    fn drop(&mut self) {
        // Clear registered per-seat state before making this slot available to
        // a different account, including when construction failed partway.
        sunrise_hooks::engine::release_seat(self.number);
        self.pool.0.borrow_mut().remove(&self.number);
    }
}

/// Only one CPU/UI generation is prepared at a time, including after cancel.
#[derive(Default, Clone)]
pub(in crate::game) struct ResourceWorkers(Arc<AtomicBool>);
impl ResourceWorkers {
    pub(in crate::game) fn busy(&self) -> bool { self.0.load(Ordering::Acquire) }
}
struct Permit(Arc<AtomicBool>);
impl Drop for Permit {
    fn drop(&mut self) { self.0.store(false, Ordering::Release); }
}

/// The `Resources` borrow comes from the real loading lifetime; do not leak an
/// extra Arc per account or extend it past the host application.
pub(in crate::game) struct GameFactory<'a, 'host> {
    pub resources: &'a Arc<Resources>,
    pub host: &'host ClientGame<'a>,
    pub seats: Seats,
    pub workers: ResourceWorkers,
}

struct Prepared {
    cpu: GameCpuResources,
    gui: UiResources,
    // These pack objects hold per-world frame, biome, emitter and sound state;
    // never share them between separate account games.
    environments: Option<Arc<[sunrise_level::environment::Environment; 3]>>,
    particles: Option<Arc<sunrise_client::particles::polytone::Registry>>,
}

enum Phase { Waiting, Preparing(Receiver<Result<Prepared, ()>>), Running, Ended }

pub(in crate::game) struct GameSession<'a> {
    resources: &'a Arc<Resources>,
    client_res: Arc<OnceLock<ClientResources>>,
    pack: PackResources,
    client_pack: ClientPackResources,
    options: Options,
    settings: Settings,
    serve_integrated: integrated_link::Serve,
    run_component_harness: integrated_link::RunComponentHarness,
    session_verifier: sunrise_sim::lan::SessionVerifier,
    profile_resolver: integrated_link::ProfileResolverFactory,
    identity: Option<Identity>,
    key: String,
    address: String,
    options_file: PathBuf,
    widgets: widgets::Saved,
    seat: Seat,
    workers: ResourceWorkers,
    cancelled: Arc<AtomicBool>,
    phase: Phase,
    game: Option<Box<ClientGame<'a>>>,
    stepper: Option<BackgroundStepper>,
    had_connection: bool,
    visible: bool,
}

/// The directory component is validated before it is joined; existing symlinks
/// at the account level are rejected rather than writing into another profile.
fn account_options(key: &str) -> Result<PathBuf, Failure> {
    let component = options_directory(key).ok_or(Failure::Resources)?;
    let root = sunrise_gameplay_common::game::game_dir().canonicalize().map_err(|_| Failure::Resources)?;
    let mut dir = root.clone();
    for component in ["splitscreen", ".background", component.as_str()] {
        dir.push(component);
        if std::fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(Failure::Resources);
        }
        std::fs::create_dir_all(&dir).map_err(|_| Failure::Resources)?;
        dir = dir.canonicalize().map_err(|_| Failure::Resources)?;
        if !dir.starts_with(&root) { return Err(Failure::Resources); }
    }
    let options = dir.join("options.txt");
    if std::fs::symlink_metadata(&options).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(Failure::Resources);
    }
    Ok(options)
}

/// Stop only this game's camera, connection and client tasks while its seat
/// and options turn are active. Also used on partial startup failure.
fn close_game(game: &mut ClientGame<'_>) {
    super::multiaccount_camera::stop_game(game);
    game.connection_left(sunrise_hooks::connection::Left::Disconnected);
    if game.client.remote.is_some() {
        // Match normal remote-world cleanup before dropping native handles.
        game.client_logging_out();
    }
    if let Some(remote) = game.client.remote.as_mut() { remote.session.disconnect(); }
    game.close_client_tasks();
}

impl<'a> Factory for GameFactory<'a, '_> {
    type Session = GameSession<'a>;
    fn start(&mut self, key: &str, identity: Identity, address: &str) -> Result<Self::Session, Failure> {
        // Server-provided pack layers belong to that connection; don't quietly
        // carry them into a different one. A future implementation rebuilds them.
        if !self.host.client.server_packs.0.active.is_empty()
            || self.host.client.pack_reload.0.is_some() || self.host.client.pending_pack_reload
        { return Err(Failure::ResourcesChanged); }
        let seat = self.seats.acquire().ok_or(Failure::Resources)?;
        let options_file = account_options(key)?;
        let mut settings = self.host.client.settings.clone();
        settings.extras.agent_control = false;
        settings.render_distance = settings.render_distance.min(4);
        let options = self.host.common.options.multiaccount_headless(identity.name.clone(), settings.render_distance);
        Ok(GameSession {
            resources: self.resources,
            client_res: self.host.client.client_res.clone(),
            pack: self.host.common.pack.clone(),
            client_pack: self.host.client.client_pack.clone(),
            options, settings,
            serve_integrated: self.host.client.serve_integrated,
            run_component_harness: self.host.client.run_component_harness,
            session_verifier: self.host.client.session_verifier.clone(),
            profile_resolver: self.host.client.profile_resolver,
            identity: Some(identity), key: key.to_owned(), address: address.to_owned(),
            options_file, widgets: widgets::Saved::default(), seat, workers: self.workers.clone(),
            cancelled: Arc::new(AtomicBool::new(false)), phase: Phase::Waiting,
            game: None, stepper: None, had_connection: false, visible: false,
        })
    }
}

impl<'a> GameSession<'a> {
    /// The seat, options and widgets must accompany every borrowed game turn.
    pub(in crate::game) fn with_game<T>(
        &mut self, operation: impl FnOnce(&mut ClientGame<'a>) -> T,
    ) -> Option<T> {
        let _turn = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number)?;
        self.game.as_deref_mut().map(operation)
    }

    pub(in crate::game) fn set_visible(&mut self, visible: bool, now: Instant) {
        self.visible = visible;
        if !visible {
            if let Some(game) = self.game.as_deref_mut() {
                self.stepper = Some(BackgroundStepper::new(game, now));
            }
        }
    }
}

impl Session for GameSession<'_> {
    fn step(&mut self, now: Instant) -> Option<Instant> {
        if matches!(self.phase, Phase::Waiting) {
            if self.workers.0.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
                return Some(now + POLL);
            }
            let permit = Permit(self.workers.0.clone());
            let cancelled = self.cancelled.clone();
            let source = self.pack.source.clone();
            let data = self.pack.data_source.clone();
            let data_changes = self.pack.data_changes.clone();
            let mod_layers = self.pack.mod_layers.clone();
            let registry = self.pack.assets.registry;
            let load_environments = self.client_pack.environments.is_some();
            let load_particles = self.client_pack.polytone_particles.is_some();
            let vanilla = self.options.resources.clone();
            let library = self.client_pack.render.model_library.clone().ok();
            let limit = sunrise_client::hud::MAX_ATLAS_SIZE;
            let (sender, receiver) = mpsc::sync_channel(1);
            let spawned = std::thread::Builder::new().name("starling-helper-resources".into()).spawn(move || {
                let _permit = permit;
                let result = (|| {
                    if cancelled.load(Ordering::Acquire) { return Err(()); }
                    let gui = UiResources::load_with_limit(&source, &vanilla, limit).map_err(|_| ())?;
                    if cancelled.load(Ordering::Acquire) { return Err(()); }
                    let root = sunrise_assets::resource_source::ResourceRoot::new(
                        vanilla, sunrise_gameplay_common::game::packs_common::cache_dir(), source,
                    ).with_data(data, data_changes).with_mod_layers(mod_layers);
                    let cpu = GameCpuResources::load(&root, None, library.as_deref(), true).map_err(|_| ())?;
                    if cancelled.load(Ordering::Acquire) { return Err(()); }
                    let environments = if load_environments {
                        Some(super::resource_tables_client::pack_environments(&root).ok_or(())?)
                    } else { None };
                    if cancelled.load(Ordering::Acquire) { return Err(()); }
                    let particles = if load_particles {
                        Some(super::resource_tables_client::pack_particles(&root, registry).ok_or(())?)
                    } else { None };
                    if cancelled.load(Ordering::Acquire) { return Err(()); }
                    Ok(Prepared { cpu, gui, environments, particles })
                })();
                let _ = sender.send(result);
            });
            if spawned.is_err() { self.phase = Phase::Ended; return None; }
            self.phase = Phase::Preparing(receiver);
            return Some(now + POLL);
        }
        if let Phase::Preparing(receiver) = &self.phase {
            let prepared = match receiver.try_recv() {
                Ok(Ok(prepared)) => prepared,
                Err(TryRecvError::Empty) => return Some(now + POLL),
                Ok(Err(())) | Err(TryRecvError::Disconnected) => { self.phase = Phase::Ended; return None; }
            };
            let Some(identity) = self.identity.take() else { self.phase = Phase::Ended; return None; };
            let Some(_turn) = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number) else {
                self.phase = Phase::Ended; return None;
            };
            let audio = sunrise_client::audio::Audio::silent(&self.pack.source);
            let mut client_pack = self.client_pack.clone();
            client_pack.environments = prepared.environments;
            client_pack.polytone_particles = prepared.particles;
            let game = ClientGame::new(
                self.resources, self.client_res.clone(), self.pack.clone(), client_pack,
                prepared.gui, self.options.clone(), self.settings.clone(), audio, Some(prepared.cpu),
                self.serve_integrated, self.run_component_harness, self.session_verifier.clone(), self.profile_resolver,
            );
            let Ok(mut game) = game else { self.phase = Phase::Ended; return None; };
            game.set_multiaccount_identity(identity.auth);
            game.client.multiaccount_background = true;
            game.client.split_account_key = Some(self.key.clone());
            if game.connect_server(&self.address, &identity.name).is_err() {
                close_game(&mut game);
                self.phase = Phase::Ended; return None;
            }
            self.had_connection = game.client.remote.is_some();
            self.stepper = Some(BackgroundStepper::new(&mut game, now));
            self.game = Some(Box::new(game));
            self.phase = Phase::Running;
        }
        if !matches!(self.phase, Phase::Running) { return None; }
        if self.visible {
            let game = self.game.as_ref()?;
            if game.common.error.is_some() || game.client.title.0.is_some()
                || (self.had_connection && game.client.remote.is_none() && game.client.pending_entry.0.is_none())
            { return None; }
            return Some(now + Duration::from_millis(50));
        }
        let Some(_turn) = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number) else { return None; };
        let game = self.game.as_mut()?;
        let next = self.stepper.as_mut()?.step(game, now)?;
        self.had_connection |= game.client.remote.is_some();
        if game.common.error.is_some() || game.client.title.0.is_some()
            || (self.had_connection && game.client.remote.is_none() && game.client.pending_entry.0.is_none())
        { return None; }
        Some(next)
    }

    fn ready(&self) -> bool { self.game.is_some() }
    fn online(&self) -> bool {
        self.game.as_ref().and_then(|game| game.client.remote.as_ref())
            .is_some_and(|remote| remote.logged_in && remote.joined)
    }
    fn send(&mut self, message: &str) {
        let Some(_turn) = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number) else { return; };
        if let Some(game) = self.game.as_mut() { let _ = game.send_chat(message); }
    }
    fn bot(&mut self, command: super::multiaccount_baritone::Command) {
        let Some(_turn) = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number) else { return; };
        if let Some(game) = self.game.as_mut() { game.baritone_queue(command); }
    }
    fn take_reports(&mut self) -> Vec<sunrise_client::text::Text> {
        let Some(_turn) = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number) else { return Vec::new(); };
        self.game.as_mut().map_or_else(Vec::new, |game| game.take_baritone_reports())
    }
    fn snapshot(&mut self) -> Option<super::multiaccount_state::AccountSnapshot> {
        let _turn = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number)?;
        let game = self.game.as_mut()?;
        let player = game.common.player.as_ref()?;
        let serial = game.client.remote.as_ref()?.session.serial();
        Some(super::multiaccount_state::AccountSnapshot {
            inventory: game.common.inventory.iter().take(36).map(|item| item.as_ref().map(|stack|
                sunrise_items::item_nbt::item_to_nbt(stack, game.common.res.items())
            )).collect(),
            selected: game.common.selected.min(8),
            position: [player.position.x, player.position.y, player.position.z],
            health: player.health.health(), food: player.health.food.food,
            server: game.server_address().map(str::to_owned),
            follow_targets: game.follow_candidates().into_iter().map(|(uuid, name)|
                super::multiaccount_state::FollowTarget { uuid, name, clone_session: serial }
            ).collect(),
        })
    }
    fn following(&self) -> bool {
        self.game.as_ref().is_some_and(|game| game.baritone_following())
    }
    fn valid_target(&mut self, session: Option<u64>, uuid: u128, name: &str) -> bool {
        let Some(_turn) = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number) else { return false; };
        let Some(game) = self.game.as_mut() else { return false; };
        let Some(current) = game.client.remote.as_ref().map(|r| r.session.serial()) else { return false; };
        session.is_none_or(|selected| selected == current)
            && game.valid_follow_candidate(current, uuid, name)
    }
    fn follow(&mut self, target: Option<(u128, String)>) {
        let Some(_turn) = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number) else { return; };
        if let Some(game) = self.game.as_mut() {
            game.baritone_stop_follow();
            if let Some((uuid, name)) = target {
                game.baritone_queue(super::multiaccount_baritone::Command::FollowTarget { uuid, name });
            }
        }
    }
    fn mirror_session(&self, source_uuid: u128) -> Option<u64> {
        let game = self.game.as_ref()?;
        let remote = game.client.remote.as_ref()?;
        (remote.profile != source_uuid && !game.baritone_busy() && game.common.player.is_some()
            && game.client.title.0.is_none()).then(|| remote.session.serial())
    }
    fn mirror(&mut self, target_session: u64, movement: Option<super::multiaccount_mirror::Movement>) -> bool {
        let Some(_turn) = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number) else { return false; };
        let Some(game) = self.game.as_mut() else { return false; };
        let valid = game.client.remote.as_ref().is_some_and(|r| r.session.serial() == target_session)
            && game.common.player.is_some() && game.client.title.0.is_none()
            && game.client.screen != super::Screen::Dead && !game.baritone_busy();
        // None stops the mirror, while an unavailable source is explicitly
        // neutralised by the manager using Movement::default().
        game.client.multiaccount_mirror = if valid { movement } else { None };
        valid
    }
    fn disconnect(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        if let Some(_turn) = Turn::enter(&mut self.widgets, self.options_file.clone(), self.seat.number) {
            if let Some(game) = self.game.as_mut() {
                // The manager can remove a failed session without a separate
                // camera stop turn; close while this helper's seat is active.
                close_game(game);
            }
            self.game = None;
        }
        self.phase = Phase::Ended;
        self.identity = None;
    }
}
impl Drop for GameSession<'_> {
    fn drop(&mut self) { self.disconnect(); }
}
