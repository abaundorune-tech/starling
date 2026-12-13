//! Bind the account manager to the window game's lifetime and event-loop turns.
//! This is an unfinished integration, not a releasable Preview build.
use super::{
    multiaccount_manager::{Context, Manager},
    multiaccount_display::Display,
    multiaccount_state::Command,
    multiaccount_session::{GameFactory, GameSession, Seats},
};
use crate::game::ClientGame;
use std::{sync::Arc, time::Instant};
use sunrise_gameplay_common::game::Resources;
use winit::{application::ApplicationHandler, event::{DeviceEvent, DeviceId, WindowEvent}, event_loop::{ActiveEventLoop, ControlFlow}, window::WindowId};

#[derive(Clone)]
struct LeaderInfo {
    serial: u64,
    uuid: u128,
    name: String,
    route: Option<String>,
    ready: bool,
}
fn connection(game: &ClientGame<'_>) -> Option<LeaderInfo> {
    let remote = game.client.remote.as_ref()?;
    if game.client.integrated.is_some() || game.common.error.is_some() { return None; }
    Some(LeaderInfo {
        serial: remote.session.serial(), uuid: remote.profile,
        name: remote.profile_name.clone(), route: game.server_address().map(str::to_owned),
        ready: remote.logged_in && remote.joined && game.common.player.is_some()
            && game.client.title.0.is_none() && game.client.pack_reload.0.is_none()
            && !game.client.pending_pack_reload && game.client.server_packs.0.active.is_empty(),
    })
}

fn movement_source(game: &mut ClientGame<'_>, now: Instant) -> Option<(u128, u64, super::multiaccount_mirror::Movement)> {
    let remote = game.client.remote.as_ref()?;
    let (uuid, serial) = (remote.profile, remote.session.serial());
    let ready = !game.client.multiaccount_background && game.client.focused && game.client.title.0.is_none()
        && game.common.player.is_some() && game.client.screen == super::Screen::Playing
        && !game.dialog_open() && game.client.book.is_none() && game.client.sign_edit.is_none()
        && game.remote_movement_ready();
    let movement = game.client.multiaccount_input
        .filter(|(source, at, _)| *source == serial && now.saturating_duration_since(*at) <= std::time::Duration::from_millis(250))
        .map_or_else(Default::default, |(_, _, movement)| super::multiaccount_mirror::gated(movement, ready));
    if !ready { game.client.multiaccount_input = None; }
    Some((uuid, serial, movement))
}

pub(in crate::game) struct Runtime<'a> {
    resources: &'a Arc<Resources>,
    manager: Manager<GameSession<'a>>,
    seats: Seats,
    display: Display,
    camera: Option<super::multiaccount_camera::Camera>,
}
impl<'a> Runtime<'a> {
    pub(in crate::game) fn new(resources: &'a Arc<Resources>) -> Self {
        Self { resources, manager: Manager::default(), seats: Seats::default(), display: Display::default(), camera: None }
    }

    fn selected_leader(&mut self, host: &ClientGame<'a>, key: Option<&str>) -> Option<LeaderInfo> {
        match key {
            None => connection(host),
            Some(key) => self.manager.with_session(key, |session| session.with_game(|game| {
                let same_pack = super::multiaccount_pack_compat::same(
                    &host.client.client_pack.render, &host.common.pack.source, &host.common.pack.data_source,
                    &game.client.client_pack.render, &game.common.pack.source, &game.common.pack.data_source,
                );
                let mut current = connection(game)?;
                current.ready &= same_pack;
                Some(current)
            })).flatten().flatten(),
        }
    }

    /// Clear images tied to a lost device before a redraw can rebuild its renderer.
    fn invalidate_lost_camera(&mut self, host: &mut ClientGame<'a>) {
        if self.camera.is_none() { return; }
        let lost = if self.display.visible().is_some() {
            self.display.with_visible(host, &mut self.manager, |game|
                game.client.renderer.0.as_ref().is_none_or(|renderer| renderer.device_lost()))
                .unwrap_or(true)
        } else {
            host.client.renderer.0.as_ref().is_none_or(|renderer| renderer.device_lost())
        };
        if lost { super::multiaccount_camera::stop(&mut self.camera, &mut self.manager, &mut host.client.multiaccount); }
    }

    /// Lend the current window renderer only while updating the separate offscreen camera.
    fn sync_camera(&mut self, host: &mut ClientGame<'a>) {
        let visible = self.display.visible().map(str::to_owned);
        let borrowed = if visible.is_some() {
            self.display.with_visible(host, &mut self.manager, |game| {
                let enabled = game.local_multiaccount_card_open() && !game.common.options.headless
                    && game.client.pack_reload.0.is_none() && !game.client.pending_pack_reload;
                (game.client.window.0.clone(), game.client.renderer.0.take(), enabled)
            })
        } else {
            let enabled = host.local_multiaccount_card_open() && !host.common.options.headless
                && host.client.pack_reload.0.is_none() && !host.client.pending_pack_reload;
            Some((host.client.window.0.clone(), host.client.renderer.0.take(), enabled))
        };
        let Some((window, renderer, enabled)) = borrowed else {
            super::multiaccount_camera::stop(&mut self.camera, &mut self.manager, &mut host.client.multiaccount);
            return;
        };
        let compatible = host.client.multiaccount.dashboard_key.as_deref().is_some_and(|key|
            self.manager.with_session(key, |session| session.with_game(|game|
                super::multiaccount_pack_compat::same(
                    &host.client.client_pack.render, &host.common.pack.source, &host.common.pack.data_source,
                    &game.client.client_pack.render, &game.common.pack.source, &game.common.pack.data_source,
                )
            )).flatten().unwrap_or(false)
        );
        super::multiaccount_camera::sync(&mut self.camera, &mut self.manager, &mut host.client.multiaccount,
            window, renderer.as_deref(), enabled && compatible, visible.as_deref());
        if let Some(key) = visible {
            let restored = self.manager.with_session(&key, |session| session.with_game(|game| {
                game.client.renderer.0 = renderer;
            })).flatten().is_some();
            if !restored { log::error!("Starling: visible account disappeared while restoring its renderer"); }
        } else { host.client.renderer.0 = renderer; }
    }

    /// Includes detached readers, writers and resource loaders even after their Session has been dropped.
    fn draining(&self) -> bool {
        self.seats.reap();
        sunrise_hooks::helper_workers::draining()
    }

    fn tick(&mut self, host: &mut ClientGame<'a>, now: Instant, event_loop: &ActiveEventLoop) -> Option<Instant> {
        // Resource reloads must not start while helper games, preparation, or
        // detached network workers may still hold the old generation. Restore the native
        // window first, then drain the group and wait without blocking the loop.
        if host.client.multiaccount_deferred_selection || host.client.multiaccount_deferred_server_packs {
            super::multiaccount_camera::stop(&mut self.camera, &mut self.manager, &mut host.client.multiaccount);
            if let Err(error) = self.display.show_host(host, &mut self.manager, event_loop) {
                log::error!("Starling: cannot restore window for resource reload: {error}");
                event_loop.exit();
                return None;
            }
            // Cancel queued clicks too; a late start must not recreate the group
            // between draining the old generation and installing its replacement.
            self.manager.shutdown(&mut host.client.multiaccount);
            if self.draining() {
                host.client.multiaccount_block_reload = true;
                return Some(now + std::time::Duration::from_millis(100));
            }
            host.client.multiaccount_block_reload = false;
            host.client.multiaccount_deferred_server_packs = false;
            if std::mem::take(&mut host.client.multiaccount_deferred_selection) {
                host.reload_packs();
            }
        }
        // The manager drops the group on a serial change. A reconnect can
        // replace Some(old) with Some(new) between two window events, so merely
        // checking that a leader exists would discard the only native surface.
        if let Some(bound) = self.manager.leader_serial() {
            let key = host.client.multiaccount.leader_key.clone();
            let observed = self.selected_leader(host, key.as_deref()).map(|info| info.serial);
            if super::multiaccount_leader::retired_group(
                Some(bound), observed, Arc::ptr_eq(self.resources, &host.common.res),
            ) {
                self.shutdown(host, event_loop);
                return Some(now + std::time::Duration::from_millis(1));
            }
        }
        // A view/stop command may remove the camera game or hand its renderer
        // to the window. Relinquish our offscreen renderer first.
        if !host.client.multiaccount.commands.is_empty()
            || host.client.pack_reload.0.is_some() || host.client.pending_pack_reload
            || !host.client.server_packs.0.active.is_empty()
            || (self.display.visible().is_none() && host.client.remote.is_none())
        {
            super::multiaccount_camera::stop(&mut self.camera, &mut self.manager, &mut host.client.multiaccount);
        }
        // Restore the host before any manager operation can remove the account
        // currently owning the window. Never discard a live native surface.
        if let Some(key) = self.display.visible().map(str::to_owned) {
            let owner_key = host.client.multiaccount.leader_key.clone();
            let owner_alive = owner_key.as_deref().is_none_or(|owner|
                self.selected_leader(host, Some(owner)).is_some());
            let helper_alive = self.manager.with_session(&key, |session| session.with_game(|game| {
                game.common.error.is_none() && game.client.title.0.is_none()
                    && (game.client.remote.is_some() || game.client.pending_entry.0.is_some())
            })).flatten().unwrap_or(false);
            if !helper_alive || !owner_alive || (host.client.remote.is_none() && owner_key.is_none()) || host.common.error.is_some()
                || host.client.pack_reload.0.is_some() || host.client.pending_pack_reload
                || !host.client.server_packs.0.active.is_empty()
                || !self.display.host_compatible(host)
            {
                if let Err(error) = self.display.show_host(host, &mut self.manager, event_loop) {
                    log::error!("Starling: cannot restore the host window: {error}");
                    event_loop.exit();
                    return None;
                }
            }
        }
        // If the process host has disconnected but a helper was explicitly
        // designated leader, keep its live group and offer that leader the
        // window once. Do not retry a failed renderer transfer every frame.
        if self.display.visible().is_none() && host.client.remote.is_none()
            && host.common.error.is_none() && !host.client.multiaccount.switch_failed
            && let Some(key) = host.client.multiaccount.leader_key.clone()
            && self.selected_leader(host, Some(&key)).is_some_and(|leader| leader.ready)
        {
            if let Err(error) = self.display.show(host, &mut self.manager, Some(&key), event_loop) {
                host.client.multiaccount.switch_failed = true;
                log::warn!("Starling: cannot show designated leader: {error}");
            }
        }
        self.process_views(host, event_loop);
        let leader_key = host.client.multiaccount.leader_key.clone();
        let current = if Arc::ptr_eq(self.resources, &host.common.res) {
            self.selected_leader(host, leader_key.as_deref())
        } else { None };
        let leader = current.as_ref().map(|r| r.serial);
        let active_uuid = current.as_ref().map(|r| r.uuid);
        let host_name = host.common.options.player_name();
        let host_key = sunrise_client::accounts::player_key();
        let host_uuid = host.client.remote.as_ref().map(|r| r.profile);
        let active_name = current.as_ref().map_or(host_name.as_str(), |r| r.name.as_str());
        let active_key = if leader_key.is_some() { leader_key.as_deref() } else { host_key.as_deref() };
        let route = current.as_ref().and_then(|r| r.route.as_deref());
        let generation = host.client.client_pack.render.generation;
        let pack_identity = Arc::as_ptr(&host.client.client_pack.render) as usize;
        // Server pack layers are connection-specific. Treat an active host
        // layer as incompatible even after its reload has finished, so neither
        // live helpers nor pending authorizations can inherit that layer.
        let reloading = host.client.pack_reload.0.is_some() || host.client.pending_pack_reload
            || !host.client.server_packs.0.active.is_empty();
        let source = if self.display.visible().is_some() {
            self.display.with_visible(host, &mut self.manager, |game| movement_source(game, now)).flatten()
        } else { movement_source(host, now) };
        let source_uuid = source.map(|s| s.0);
        let source_serial = source.map(|s| s.1);
        let movement = source.map(|s| s.2);
        let ctx = Context {
            leader, route, generation, pack_identity, reloading,
            active_key, active_uuid, active_name, host_key: host_key.as_deref(), host_uuid,
            host_name: &host_name, source_uuid, source_serial, movement,
        };
        // Keeping the state outside the host for this turn avoids aliasing the
        // factory's immutable resource snapshot with the mutable UI queue.
        let mut state = std::mem::take(&mut host.client.multiaccount);
        state.leader = leader;
        state.host_serial = host.client.remote.as_ref().map(|r| r.session.serial());
        if leader.is_none() { state.leader_key = None; }
        let mut factory = GameFactory { resources: self.resources, host, seats: self.seats.clone() };
        let wake = self.manager.tick(&mut state, &ctx, &mut factory, now);
        let draining = self.draining();
        host.client.multiaccount_block_reload = self.manager.has_entries() || draining;
        let reports: Vec<_> = state.reports.drain(..).collect();
        host.client.multiaccount = state;
        self.sync_camera(host);
        if self.display.visible().is_some() {
            self.display.with_visible(host, &mut self.manager, |game| game.refresh_multiaccount_dashboard());
        } else {
            host.refresh_multiaccount_dashboard();
        }
        for report in reports {
            if self.display.visible().is_some() {
                self.display.with_visible(host, &mut self.manager, |game| game.chat_line(report));
            } else { host.chat_line(report); }
        }
        // Wake again after detached work ends even if no live entries remain.
        let drain_wake = draining.then_some(now + std::time::Duration::from_millis(100));
        wake.into_iter().chain(drain_wake).min()
    }

    fn process_views(&mut self, host: &mut ClientGame<'a>, event_loop: &ActiveEventLoop) {
        let current_key = host.client.multiaccount.leader_key.clone();
        let mut leader = self.selected_leader(host, current_key.as_deref()).map(|r| r.serial);
        let mut commands = std::mem::take(&mut host.client.multiaccount.commands);
        let mut remaining = std::collections::VecDeque::new();
        while let Some(command) = commands.pop_front() {
            if !command.belongs_to(leader) { continue; }
            match command {
                Command::View { key, .. } => {
                    let result = self.display.show(host, &mut self.manager, key.as_deref(), event_loop);
                    host.client.multiaccount.switch_failed = result.is_err();
                    if let Err(error) = result { log::warn!("Starling: account view: {error}"); }
                }
                Command::ViewInventory { key, .. } => {
                    let result = self.display.show(host, &mut self.manager, Some(&key), event_loop);
                    host.client.multiaccount.switch_failed = result.is_err();
                    if let Err(error) = result { log::warn!("Starling: account inventory: {error}"); }
                    else { self.display.with_visible(host, &mut self.manager, |game| game.open_inventory_key_action()); }
                }
                Command::Promote { key, leader: expected } => {
                    let current_key = host.client.multiaccount.leader_key.clone();
                    let current = self.selected_leader(host, current_key.as_deref());
                    let target = self.selected_leader(host, key.as_deref());
                    let compatible = current.as_ref().zip(target.as_ref()).is_some_and(|(a, b)|
                        a.serial == expected && a.ready && b.ready && a.serial != b.serial
                            && a.route.is_some() && a.route == b.route);
                    let transferred = compatible && target.as_ref().is_some_and(|next|
                        self.manager.transfer_leader(expected, next.serial, &mut host.client.multiaccount));
                    host.client.multiaccount.promote_failed = !transferred;
                    if transferred {
                        leader = target.as_ref().map(|next| next.serial);
                        host.client.multiaccount.leader_key = key;
                        host.client.multiaccount.leader = leader;
                    }
                }
                Command::StopAll { leader: expected } if host.client.multiaccount.leader_key.is_some() => {
                    let original = connection(host);
                    let transferred = original.as_ref().is_some_and(|next| next.ready
                        && self.manager.transfer_leader(expected, next.serial, &mut host.client.multiaccount));
                    if !transferred {
                        host.client.multiaccount.promote_failed = true;
                        continue;
                    }
                    let next = original.unwrap().serial;
                    host.client.multiaccount.leader_key = None;
                    host.client.multiaccount.leader = Some(next);
                    leader = Some(next);
                    remaining.push_back(Command::StopAll { leader: next });
                    remaining.append(&mut commands);
                    break;
                }
                other => {
                    // Preserve command order across the display and manager:
                    // only process the leading views here; the manager handles
                    // the rest and defers later views until the next turn.
                    remaining.push_back(other);
                    remaining.append(&mut commands);
                    break;
                }
            }
        }
        let visible = self.display.visible();
        let stop_visible = remaining.iter().any(|command| command.belongs_to(leader) && match command {
            Command::Stop { key, .. } => visible == Some(key.as_str()),
            Command::StopAll { .. } => visible.is_some(),
            _ => false,
        });
        if stop_visible && let Err(error) = self.display.show_host(host, &mut self.manager, event_loop) {
            log::error!("Starling: cannot restore the host window: {error}");
            event_loop.exit();
            remaining.clear();
        }
        remaining.append(&mut host.client.multiaccount.commands);
        host.client.multiaccount.commands = remaining;
    }

    fn shutdown(&mut self, host: &mut ClientGame<'a>, event_loop: &ActiveEventLoop) {
        super::multiaccount_camera::stop(&mut self.camera, &mut self.manager, &mut host.client.multiaccount);
        if let Err(error) = self.display.show_host(host, &mut self.manager, event_loop) {
            log::error!("Starling: cannot restore host during shutdown: {error}");
            event_loop.exit();
        }
        self.manager.shutdown(&mut host.client.multiaccount);
        host.client.multiaccount_block_reload = self.draining();
    }
}

impl ClientGame<'static> {
    pub(in crate::game) fn multiaccount_window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(mut runtime) = self.client.multiaccount_runtime.take() else {
            self.window_event(event_loop, id, event);
            return;
        };
        runtime.invalidate_lost_camera(self);
        if runtime.display.visible().is_some() {
            if runtime.display.with_visible(self, &mut runtime.manager, |game| game.window_event(event_loop, id, event)).is_none() {
                log::error!("Starling: visible account disappeared during a window event");
                event_loop.exit();
            }
        } else { self.window_event(event_loop, id, event); }
        self.client.multiaccount_runtime = Some(runtime);
    }
    pub(in crate::game) fn multiaccount_device_event(&mut self, event_loop: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        let Some(mut runtime) = self.client.multiaccount_runtime.take() else {
            self.device_event(event_loop, id, event);
            return;
        };
        if runtime.display.visible().is_some() {
            if runtime.display.with_visible(self, &mut runtime.manager, |game| game.device_event(event_loop, id, event)).is_none() {
                event_loop.exit();
            }
        } else { self.device_event(event_loop, id, event); }
        self.client.multiaccount_runtime = Some(runtime);
    }
    pub(in crate::game) fn multiaccount_about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(mut runtime) = self.client.multiaccount_runtime.take() else {
            self.about_to_wait(event_loop);
            return;
        };
        runtime.invalidate_lost_camera(self);
        let now = Instant::now();
        let mut host_wake = None;
        if runtime.display.visible().is_some() {
            if runtime.display.with_visible(self, &mut runtime.manager, |game| {
                game.guard_baritone_session();
                game.about_to_wait(event_loop);
                game.advance_baritone(event_loop);
            }).is_none() {
                event_loop.exit();
            }
            host_wake = runtime.display.step_host(self, now);
            if host_wake.is_none() && self.common.error.is_some() { event_loop.exit(); }
        } else {
            self.guard_baritone_session();
            self.about_to_wait(event_loop);
            self.advance_baritone(event_loop);
        }
        let wake = if self.client.multiaccount_suspended { None } else { runtime.tick(self, now, event_loop) };
        self.client.multiaccount_runtime = Some(runtime);
        if let Some(at) = wake.into_iter().chain(host_wake).min() {
            match event_loop.control_flow() {
                ControlFlow::Poll => {},
                ControlFlow::Wait => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
                ControlFlow::WaitUntil(current) if at < current => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
                _ => {},
            }
        }
    }
    pub(in crate::game) fn suspend_multiaccount(&mut self, event_loop: &ActiveEventLoop) {
        self.client.multiaccount_suspended = true;
        if let Some(mut runtime) = self.client.multiaccount_runtime.take() {
            runtime.shutdown(self, event_loop);
            self.client.multiaccount_runtime = Some(runtime);
        }
    }
    pub(in crate::game) fn resume_multiaccount(&mut self) {
        self.client.multiaccount_suspended = false;
    }
}
