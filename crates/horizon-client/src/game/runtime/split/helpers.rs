//! Independent background sessions, one per selected account.
use super::*;
use std::sync::atomic::AtomicBool;

struct Entry {
    key: String,
    seat: usize,
    helper: helper::Helper,
}

#[derive(Default)]
pub(super) struct Helpers {
    entries: Vec<Entry>,
    mirrors: std::collections::HashMap<String, MirrorBinding>,
    /// Running members share this binding; an owner change can be committed atomically.
    owner: super::leader::Lease,
    /// Renewal may hold the account store lock and cannot be cancelled mid-request.
    /// Serialize workers, not connections: other requested accounts wait their turn.
    worker_running: Arc<AtomicBool>,
    inventory_at: Option<Instant>,
    pub(super) camera: Option<super::camera::Camera>,
}

#[derive(Clone, Copy)]
struct MirrorBinding {
    source_uuid: u128,
    source_session: u64,
    target_session: u64,
}

#[derive(Clone, Copy)]
pub(in crate::game) struct MovementSource {
    pub uuid: u128,
    pub session: u64,
    pub movement: super::movement_mirror::Movement,
}

impl Game<'_> {
    /// Read the visible person's own movement controls, including the Android stick.
    pub(in crate::game) fn movement_source(&mut self) -> Option<MovementSource> {
        let ready = self.focused && self.title.is_none() && self.player.is_some()
            && self.screen == super::super::Screen::Playing && !self.dialog_open()
            && self.book.is_none() && self.sign_edit.is_none() && self.remote_movement_ready();
        let remote = self.remote.as_mut()?;
        // Discard, not merely mask, a sample when readiness is lost: restoring
        // focus or a chunk must wait for a fresh local tick before replaying input.
        if !ready { remote.processed_movement = Default::default(); }
        let movement = super::movement_mirror::gated(remote.processed_movement, ready);
        Some(MovementSource { uuid: remote.profile, session: remote.session.serial(),
            movement })
    }
}

/// Distinct saved providers may still name the same Minecraft player.
fn duplicate_identity(existing: (u128, &str), incoming: (u128, &str)) -> bool {
    existing.0 == incoming.0 || existing.1.eq_ignore_ascii_case(incoming.1)
}

/// Visit the designated leader first without allocating or changing the stable entry order.
fn owner_first_index(step: usize, owner: Option<usize>) -> usize {
    match owner {
        Some(owner) if step == 0 => owner,
        Some(owner) if step <= owner => step - 1,
        _ => step,
    }
}

impl Helpers {
    /// Compare, validate and commit the group binding on the event-loop thread. Started
    /// connections share the binding and do not reconnect; queued/in-flight work tied to
    /// the previous route is cancelled before the new owner becomes visible.
    pub(super) fn change_owner(&mut self, expected: Option<u64>, next: Option<u64>) -> bool {
        if self.owner.owner() != expected {
            return false;
        }
        let transfer = expected.is_some() && next.is_some() && expected != next;
        if transfer {
            let Some(old) = expected else { return false };
            if self
                .entries
                .iter()
                .any(|entry| !entry.helper.belongs_to(old))
            {
                return false;
            }
            for entry in &mut self.entries {
                entry.helper.cancel_unstarted_for_transfer();
            }
        }
        self.owner.transition(expected, next)
    }

    pub(super) fn request(&mut self, key: String, leader: u64, address: Option<String>, create: bool) {
        if self.owner.owner() != Some(leader) && !self.change_owner(None, Some(leader)) {
            // A stale request cannot change the owner of existing sessions.
            return;
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
            // Never restart or replace a live connection from a stale menu action.
            if !entry.helper.active() {
                entry.helper.request(key, leader, address, create);
            }
            return;
        }
        let seat = (1..)
            .find(|seat| self.entries.iter().all(|e| e.seat != *seat))
            .expect("available background seat");
        let mut helper = helper::Helper::new(self.worker_running.clone(), seat, self.owner.clone());
        helper.request(key.clone(), leader, address, create);
        self.entries.push(Entry { key, seat, helper });
    }

    pub(super) fn with_game<T>(
        &mut self,
        key: &str,
        operation: impl FnOnce(&mut Game<'static>) -> T,
    ) -> Option<T> {
        self.entries
            .iter_mut()
            .find(|entry| entry.key == key)?
            .helper
            .with_running(|game, _, _| operation(game))
    }

    pub(super) fn mirroring(&self, key: &str) -> bool { self.mirrors.contains_key(key) }

    pub(super) fn movement_mode(&mut self, key: &str) -> super::movement_toggle::Mode {
        if self.mirroring(key) { return super::movement_toggle::Mode::Mirror; }
        if self.with_game(key, |game| game.baritone_following()).unwrap_or(false) {
            super::movement_toggle::Mode::Follow
        } else { super::movement_toggle::Mode::Off }
    }

    pub(super) fn stop_all_mirrors(&mut self) {
        let keys: Vec<_> = self.mirrors.keys().cloned().collect();
        for key in keys { self.stop_mirror(&key); }
    }

    pub(super) fn stop_mirror(&mut self, key: &str) -> bool {
        let was = self.mirrors.remove(key).is_some();
        self.with_game(key, |game| game.mirror_movement = None);
        was
    }

    pub(super) fn start_mirror(&mut self, key: &str, source: MovementSource, uuid: u128) {
        let session = self.with_game(key, |game| {
            let remote = game.remote.as_ref()?;
            (source.uuid == uuid && remote.profile != uuid && !game.baritone_busy()
                && game.title.is_none() && game.player.is_some())
                .then(|| remote.session.serial())
        }).flatten();
        let Some(target_session) = session else {
            self.with_game(key, |game| game.baritone_report(horizon_client::text::Text::translate("starling.baritone.mirror_busy", &[])));
            return;
        };
        self.stop_mirror(key);
        self.mirrors.insert(key.to_owned(), MirrorBinding { source_uuid: source.uuid, source_session: source.session, target_session });
        self.with_game(key, |game| game.baritone_report(horizon_client::text::Text::translate("starling.baritone.mirror_started", &[])));
    }

    /// Bind to exact connections, never to whichever profile later occupies their window.
    pub(super) fn sync_mirrors(&mut self, source: Option<MovementSource>, visible: Option<&str>) {
        let bindings: Vec<_> = self.mirrors.iter().map(|(k, b)| (k.clone(), *b)).collect();
        for (key, binding) in bindings {
            let current = source.filter(|s| s.uuid == binding.source_uuid && s.session == binding.source_session);
            let valid = self.with_game(&key, |game| {
                let valid = super::movement_mirror::same_sessions(
                    (binding.source_uuid, binding.source_session), binding.target_session,
                    current.map(|s| (s.uuid, s.session)),
                    game.remote.as_ref().map(|r| r.session.serial()), visible == Some(key.as_str()))
                    && game.player.is_some() && game.title.is_none()
                    && game.screen != super::super::Screen::Dead && !game.baritone_busy();
                game.mirror_movement = if valid { current.map(|s| s.movement) } else { None };
                valid
            }).unwrap_or(false);
            if !valid {
                self.mirrors.remove(&key);
                self.with_game(&key, |game| game.baritone_report(horizon_client::text::Text::translate("starling.baritone.mirror_stopped", &[])));
            }
        }
    }

    /// Close every connection before attempting any graphics recovery.
    pub(super) fn disconnect_all(&mut self) {
        for entry in &mut self.entries {
            entry.helper.disconnect();
        }
    }

    pub(super) fn stop(&mut self, key: &str) {
        self.stop_mirror(key);
        if self.camera.as_ref().is_some_and(|camera| camera.key == key) {
            self.stop_camera();
        }
        if let Some(index) = self.entries.iter().position(|e| e.key == key) {
            let mut entry = self.entries.remove(index);
            entry.helper.stop();
        }
    }

    pub(super) fn stop_all(&mut self) {
        self.stop_all_mirrors();
        self.stop_camera();
        for entry in &mut self.entries {
            entry.helper.stop();
        }
        self.entries.clear();
        let owner = self.owner.owner();
        self.change_owner(owner, None);
    }

    /// A lost or replaced group owner immediately cancels every matching background session.
    /// The caller chooses the owner; this manager does not infer it from a particular game.
    pub(super) fn guard_serial(&mut self, current: Option<u64>) -> bool {
        let mut changed = false;
        for entry in &mut self.entries {
            changed |= entry.helper.cancel_if_leader_changed(current);
        }
        if changed {
            self.stop_all();
        }
        changed
    }

    pub(super) fn active(&self) -> bool {
        self.entries.iter().any(|entry| entry.helper.active())
    }

    /// Drain reports only from running sessions, labelled with their in-game name.
    pub(super) fn take_baritone_reports(&mut self) -> Vec<(String, horizon_client::text::Text)> {
        let mut reports = Vec::new();
        for entry in &mut self.entries {
            let name = entry.helper.identity().map(|(_, name)| name.to_owned());
            if let Some(name) = name {
                entry.helper.with_running(|game, _, _| {
                    reports.extend(game.take_baritone_reports().into_iter().map(|text| (name.clone(), text)));
                });
            }
        }
        reports
    }

    pub(super) fn sync_status(&mut self, state: &mut super::super::multiaccount::State) {
        let update_inventory = self.inventory_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(1));
        if update_inventory { self.inventory_at = Some(Instant::now()); }
        // Full item components can be large. Only the selected, open dashboard
        // needs a snapshot; discard it as soon as the screen or selection changes.
        let selected = state.dashboard_key.clone();
        state.snapshots.retain(|key, _| selected.as_deref() == Some(key.as_str()));
        state.movement_modes.retain(|key, _| self.entries.iter().any(|entry| &entry.key == key));
        state.follow_targets.retain(|key, _| self.entries.iter().any(|entry| &entry.key == key));
        for entry in &mut self.entries {
            let status = state.status.entry(entry.key.clone()).or_default();
            entry.helper.sync_status(status);
            let session = entry.helper.with_running(|game, _, _|
                game.remote.as_ref().map(|remote| remote.session.serial())).flatten();
            if !matches!(status, super::super::multiaccount::Status::Online(_))
                || state.follow_targets.get(&entry.key).is_some_and(|target| Some(target.clone_session) != session) {
                state.follow_targets.remove(&entry.key);
            }
            let mode = if !matches!(status, super::super::multiaccount::Status::Online(_)) {
                super::movement_toggle::Mode::Off
            } else if self.mirrors.contains_key(&entry.key) {
                super::movement_toggle::Mode::Mirror
            } else if entry.helper.with_running(|game, _, _| game.baritone_following()).unwrap_or(false) {
                super::movement_toggle::Mode::Follow
            } else { super::movement_toggle::Mode::Off };
            state.movement_modes.insert(entry.key.clone(), mode);
            if let Some(detail) = entry.helper.failure_detail() {
                state.failure_details.insert(entry.key.clone(), detail.to_owned());
            } else {
                state.failure_details.remove(&entry.key);
            }
            if !matches!(status, super::super::multiaccount::Status::Online(_)) {
                state.snapshots.remove(&entry.key);
                continue;
            }
            if selected.as_deref() == Some(entry.key.as_str())
                && (update_inventory || !state.snapshots.contains_key(&entry.key))
            {
                let snapshot = entry.helper.with_running(|game, _, _| {
                    let player = game.player.as_ref()?;
                    Some(super::super::multiaccount::AccountSnapshot {
                        inventory: game.inventory.iter().take(36).map(|item|
                            item.as_ref().map(horizon_items::item_nbt::item_to_nbt)
                        ).collect(),
                        selected: game.selected.min(8),
                        position: [player.position.x, player.position.y, player.position.z],
                        health: player.health.health(),
                        food: player.health.food.food,
                        server: game.server_address().map(str::to_owned),
                        follow_targets: game.follow_candidates().into_iter().filter_map(|(uuid, name)| {
                            Some(super::super::multiaccount::FollowTarget {
                                uuid, name, clone_session: game.remote.as_ref()?.session.serial(),
                            })
                        }).collect(),
                    })
                }).flatten();
                if let Some(snapshot) = snapshot { state.snapshots.insert(entry.key.clone(), snapshot); }
                else { state.snapshots.remove(&entry.key); }
            }
        }
    }

    pub(super) fn update(
        &mut self,
        host: &mut Game<'_>,
        res: &mut Option<&'static Arc<super::super::Resources>>,
        visible: Option<&str>,
        leader: Option<&super::leader::Snapshot>,
        owner_key: Option<&str>,
    ) -> Option<Instant> {
        if self.guard_serial(leader.map(|snapshot| snapshot.serial)) {
            return None;
        }
        let mut earliest: Option<Instant> = None;
        let owner =
            owner_key.and_then(|key| self.entries.iter().position(|entry| entry.key == key));
        for step in 0..self.entries.len() {
            let index = owner_first_index(step, owner);
            let (before, rest) = self.entries.split_at_mut(index);
            let (current, after) = rest.split_first_mut().expect("valid entry");
            if visible == Some(current.key.as_str()) {
                continue;
            }
            let taken = |uuid: u128, name: &str| {
                before.iter().chain(after.iter()).any(|e| {
                    e.helper.identity().is_some_and(|identity| {
                        duplicate_identity(identity, (uuid, name))
                    })
                })
            };
            if let Some(next) = current.helper.update(
                host,
                res,
                leader,
                owner_key == Some(current.key.as_str()),
                taken,
            ) {
                earliest = Some(earliest.map_or(next, |old| old.min(next)));
            }
            // If the designated helper dropped its connection during this step, do not
            // step later members under a dead owner. The outer loop closes the group.
            if owner_key == Some(current.key.as_str())
                && current.helper.with_running(|game, _, _| {
                    leader.is_some_and(|snapshot| {
                        helper::Helper::leader_serial(game) == Some(snapshot.serial)
                    })
                }) != Some(true)
            {
                return earliest;
            }
        }
        earliest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_order_visits_the_owner_first_without_reordering_entries() {
        assert_eq!(
            (0..4)
                .map(|i| owner_first_index(i, None))
                .collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
        assert_eq!(
            (0..4)
                .map(|i| owner_first_index(i, Some(0)))
                .collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
        assert_eq!(
            (0..4)
                .map(|i| owner_first_index(i, Some(2)))
                .collect::<Vec<_>>(),
            [2, 0, 1, 3]
        );
        assert_eq!(
            (0..4)
                .map(|i| owner_first_index(i, Some(3)))
                .collect::<Vec<_>>(),
            [3, 0, 1, 2]
        );
    }

    #[test]
    fn requests_for_multiple_accounts_have_distinct_seats_and_stop_independently() {
        let mut helpers = Helpers::default();
        for i in 0..8 {
            helpers.request(format!("account{i}"), 7, None, false);
        }
        assert_eq!(helpers.entries.len(), 8);
        let seats: std::collections::HashSet<_> = helpers.entries.iter().map(|e| e.seat).collect();
        assert_eq!(seats.len(), 8);
        helpers.request("account1".into(), 7, None, false);
        assert_eq!(helpers.entries.len(), 8);
        helpers.stop("account1");
        assert_eq!(helpers.entries.len(), 7);
        assert!(
            helpers
                .entries
                .iter()
                .any(|e| e.key == "account2" && e.helper.active())
        );
        helpers.request("account9".into(), 7, None, false);
        assert_eq!(helpers.entries.len(), 8);
        let seats: std::collections::HashSet<_> = helpers.entries.iter().map(|e| e.seat).collect();
        assert_eq!(seats.len(), 8);
        helpers.stop_all();
        assert!(helpers.entries.is_empty());
    }

    #[test]
    fn losing_or_replacing_the_leader_cancels_every_requested_account() {
        for replacement in [None, Some(8)] {
            let mut helpers = Helpers::default();
            for i in 0..8 {
                helpers.request(format!("account{i}"), 7, None, false);
            }
            assert!(!helpers.guard_serial(Some(7)));
            assert!(helpers.guard_serial(replacement));
            assert!(helpers.entries.is_empty());
        }
    }

    #[test]
    fn owner_transition_rejects_stale_actions_and_cancels_queued_work() {
        let mut helpers = Helpers::default();
        helpers.request("first".into(), 7, None, false);
        helpers.request("second".into(), 7, None, false);
        assert!(!helpers.change_owner(Some(6), Some(8)));
        assert!(helpers.active());
        assert!(helpers.change_owner(Some(7), Some(8)));
        assert!(!helpers.active());
        let mut state = super::super::super::multiaccount::State::default();
        helpers.sync_status(&mut state);
        assert!(state.status.values().all(|status| matches!(
            status,
            super::super::super::multiaccount::Status::Failed(
                super::super::super::multiaccount::Failure::LeaderChanged
            )
        )));
        helpers.request("first".into(), 7, None, false);
        assert!(!helpers.active(), "old owner cannot restart a helper");
        helpers.request("first".into(), 8, None, false);
        assert!(helpers.active());
        assert!(!helpers.guard_serial(Some(8)));
    }

    #[test]
    fn owner_transition_is_rejected_before_cancelling_any_mismatched_member() {
        let mut helpers = Helpers::default();
        helpers.request("first".into(), 7, None, false);
        let mut stale = helper::Helper::default();
        stale.request("stale".into(), 6, None, false);
        helpers.entries.push(Entry {
            key: "stale".into(),
            seat: 2,
            helper: stale,
        });
        assert!(!helpers.change_owner(Some(7), Some(8)));
        assert_eq!(helpers.owner.owner(), Some(7));
        assert!(helpers.entries.iter().all(|entry| entry.helper.active()));
    }

    #[test]
    fn two_profiles_cannot_connect_the_same_uuid_or_player_name() {
        assert!(duplicate_identity((1, "First"), (1, "Other")));
        assert!(duplicate_identity((1, "First"), (2, "first")));
        assert!(!duplicate_identity((1, "First"), (2, "Second")));
    }
}
