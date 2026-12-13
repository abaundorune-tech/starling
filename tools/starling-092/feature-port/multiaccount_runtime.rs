//! Bind the account manager to the window game's lifetime and event-loop turns.
//! The UI entry remains hidden until movement, global-state isolation and
//! renderer handoff have been ported as well.
use super::{
    multiaccount_manager::{Context, Manager},
    multiaccount_session::{GameFactory, GameSession, ResourceWorkers, Seats},
};
use crate::game::ClientGame;
use std::{sync::Arc, time::Instant};
use sunrise_gameplay_common::game::Resources;

pub(in crate::game) struct Runtime<'a> {
    resources: &'a Arc<Resources>,
    manager: Manager<GameSession<'a>>,
    seats: Seats,
    workers: ResourceWorkers,
}
impl<'a> Runtime<'a> {
    pub(in crate::game) fn new(resources: &'a Arc<Resources>) -> Self {
        Self { resources, manager: Manager::default(), seats: Seats::default(), workers: ResourceWorkers::default() }
    }

    fn tick(&mut self, host: &mut ClientGame<'a>, now: Instant) -> Option<Instant> {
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
        let input_ready = host.client.focused && host.client.title.0.is_none()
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
        while let Some(report) = state.reports.pop_front() { host.chat_line(report); }
        host.client.multiaccount = state;
        wake
    }

    fn shutdown(&mut self, host: &mut ClientGame<'a>) {
        self.manager.shutdown(&mut host.client.multiaccount);
    }
}

impl ClientGame<'static> {
    pub(in crate::game) fn tick_multiaccount(&mut self, now: Instant) -> Option<Instant> {
        if self.client.multiaccount_suspended { return None; }
        let mut runtime = self.client.multiaccount_runtime.take()?;
        let wake = runtime.tick(self, now);
        self.client.multiaccount_runtime = Some(runtime);
        wake
    }
    pub(in crate::game) fn suspend_multiaccount(&mut self) {
        self.client.multiaccount_suspended = true;
        if let Some(mut runtime) = self.client.multiaccount_runtime.take() {
            runtime.shutdown(self);
            self.client.multiaccount_runtime = Some(runtime);
        }
    }
    pub(in crate::game) fn resume_multiaccount(&mut self) {
        self.client.multiaccount_suspended = false;
    }
}
