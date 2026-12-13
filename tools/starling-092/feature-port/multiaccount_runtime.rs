//! Bind the account manager to the window game's lifetime and event-loop turns.
//! This is an unfinished integration, not a releasable Preview build.
use super::{
    multiaccount_manager::{Context, Manager},
    multiaccount_display::Display,
    multiaccount_state::Command,
    multiaccount_session::{GameFactory, GameSession, ResourceWorkers, Seats},
};
use crate::game::ClientGame;
use std::{sync::Arc, time::Instant};
use sunrise_gameplay_common::game::Resources;
use winit::{application::ApplicationHandler, event::{DeviceEvent, DeviceId, WindowEvent}, event_loop::{ActiveEventLoop, ControlFlow}, window::WindowId};

pub(in crate::game) struct Runtime<'a> {
    resources: &'a Arc<Resources>,
    manager: Manager<GameSession<'a>>,
    seats: Seats,
    workers: ResourceWorkers,
    display: Display,
}
impl<'a> Runtime<'a> {
    pub(in crate::game) fn new(resources: &'a Arc<Resources>) -> Self {
        Self { resources, manager: Manager::default(), seats: Seats::default(), workers: ResourceWorkers::default(), display: Display::default() }
    }

    fn tick(&mut self, host: &mut ClientGame<'a>, now: Instant, event_loop: &ActiveEventLoop) -> Option<Instant> {
        // Restore the host before any manager operation can remove the account
        // currently owning the window. Never discard a live native surface.
        if let Some(key) = self.display.visible().map(str::to_owned) {
            let helper_alive = self.manager.with_session(&key, |session| session.with_game(|game| {
                game.common.error.is_none() && game.client.title.0.is_none()
                    && (game.client.remote.is_some() || game.client.pending_entry.0.is_some())
            })).flatten().unwrap_or(false);
            if !helper_alive || host.client.remote.is_none() || host.common.error.is_some()
                || host.client.pack_reload.0.is_some() || host.client.pending_pack_reload
                || !self.display.host_compatible(host)
            {
                if let Err(error) = self.display.show_host(host, &mut self.manager, event_loop) {
                    log::error!("Starling: cannot restore the host window: {error}");
                    event_loop.exit();
                    return None;
                }
            }
        }
        self.process_views(host, event_loop);
        let current = host.client.remote.as_ref().filter(|_| {
            host.client.integrated.is_none() && host.common.error.is_none()
                && Arc::ptr_eq(self.resources, &host.common.res)
        });
        let leader = current.map(|r| r.session.serial());
        let active_uuid = current.map(|r| r.profile);
        let active_name = host.common.options.player_name();
        let active_key = sunrise_client::accounts::player_key();
        let route = host.server_address().map(str::to_owned);
        let generation = host.client.client_pack.render.generation;
        let pack_identity = Arc::as_ptr(&host.client.client_pack.render) as usize;
        let reloading = host.client.pack_reload.0.is_some() || host.client.pending_pack_reload;
        let input_ready = !host.client.multiaccount_background && host.client.focused && host.client.title.0.is_none()
            && host.common.player.is_some() && host.client.screen == super::Screen::Playing
            && !host.dialog_open() && host.client.book.is_none() && host.client.sign_edit.is_none()
            && host.remote_movement_ready();
        let movement = host.client.multiaccount_input
            .filter(|(serial, at, _)| Some(*serial) == leader && now.saturating_duration_since(*at) <= std::time::Duration::from_millis(250))
            .map(|(_, _, movement)| super::multiaccount_mirror::gated(movement, input_ready));
        if !input_ready { host.client.multiaccount_input = None; }
        let ctx = Context {
            leader, route: route.as_deref(), generation, pack_identity, reloading,
            active_key: active_key.as_deref(), active_uuid, active_name: &active_name, movement,
        };
        // Keeping the state outside the host for this turn avoids aliasing the
        // factory's immutable resource snapshot with the mutable UI queue.
        let mut state = std::mem::take(&mut host.client.multiaccount);
        state.leader = leader;
        state.host_serial = leader;
        let mut factory = GameFactory { resources: self.resources, host, seats: self.seats.clone(), workers: self.workers.clone() };
        let wake = self.manager.tick(&mut state, &ctx, &mut factory, now);
        let reports: Vec<_> = state.reports.drain(..).collect();
        host.client.multiaccount = state;
        for report in reports {
            if self.display.visible().is_some() {
                self.display.with_visible(host, &mut self.manager, |game| game.chat_line(report));
            } else { host.chat_line(report); }
        }
        wake
    }

    fn process_views(&mut self, host: &mut ClientGame<'a>, event_loop: &ActiveEventLoop) {
        let leader = host.client.remote.as_ref().map(|r| r.session.serial());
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
        if let Err(error) = self.display.show_host(host, &mut self.manager, event_loop) {
            log::error!("Starling: cannot restore host during shutdown: {error}");
            event_loop.exit();
        }
        self.manager.shutdown(&mut host.client.multiaccount);
    }
}

impl ClientGame<'static> {
    pub(in crate::game) fn multiaccount_window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(mut runtime) = self.client.multiaccount_runtime.take() else {
            self.window_event(event_loop, id, event);
            return;
        };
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
            if host_wake.is_none() { event_loop.exit(); }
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
