//! Explicit per-account automation. It uses the game's existing player-action executor;
//! it never relays another account's input or sends these commands to the server.
use super::{agent, multiaccount_follow::{Decision, Policy}, event_loop::EventLoopCtl, Screen};
use crate::game::ClientGame;
use sunrise_client::text::Text;
use std::{collections::VecDeque, sync::mpsc::{self, Receiver}, time::Instant};

use super::multiaccount_baritone::Command;

struct Job {
    reply: Receiver<String>,
    work: Work,
    session: Option<u64>,
}
enum Work {
    Goto,
    Mine { block: String, left: u8 },
    Follow,
}

struct Follow {
    uuid: u128,
    name: String,
    session: Option<u64>,
    policy: Policy,
    failures: u8,
    waiting_for_chunks: bool,
}

#[derive(Default)]
pub(in crate::game) struct Baritone {
    pending: VecDeque<(Option<u64>, Command)>,
    job: Option<Job>,
    follow: Option<Follow>,
    last: Option<Text>,
    /// Results from a headless account are delivered to the visible account by Split.
    reports: Vec<Text>,
}

fn line(key: &str, argument: Option<String>) -> Text {
    let args: Vec<_> = argument.into_iter().map(Text::literal).collect();
    Text::translate(key, &args)
}

impl ClientGame<'_> {
    pub(in crate::game) fn baritone_queue(&mut self, command: Command) {
        if self.client.multiaccount_bot.pending.len() >= 8 {
            self.baritone_report(line("starling.baritone.queue_full", None));
        } else {
            let session = self.client.remote.as_ref().map(|remote| remote.session.serial());
            self.client.multiaccount_bot.pending.push_back((session, command));
        }
    }

    pub(in crate::game) fn baritone_report(&mut self, text: Text) {
        self.client.multiaccount_bot.last = Some(text.clone());
        if self.client.window.0.is_some() && !self.common.options.headless {
            self.chat_line(text);
        } else if self.client.multiaccount_bot.reports.len() < 32 {
            self.client.multiaccount_bot.reports.push(text);
        }
    }

    pub(in crate::game) fn baritone_following(&self) -> bool {
        self.client.multiaccount_bot.follow.is_some() || self.client.multiaccount_bot.pending.iter().any(|(_, command)|
            matches!(command, Command::Follow(_) | Command::FollowTarget { .. }))
    }

    /// Stop only follow and its walking task, never an unrelated agent/mining job.
    pub(in crate::game) fn baritone_stop_follow(&mut self) {
        self.client.multiaccount_bot.pending.retain(|(_, command)| !matches!(command, Command::Follow(_) | Command::FollowTarget { .. }));
        if self.client.multiaccount_bot.follow.take().is_some() {
            self.stop_follow_motion();
            self.baritone_report(line("starling.baritone.stopped", None));
        }
    }

    /// Apply a clone stop in queue order before handling later local switches.
    pub(in crate::game) fn baritone_stop_now(&mut self) {
        self.client.multiaccount_bot.pending.clear();
        self.client.multiaccount_bot.follow = None;
        if let Some(job) = self.client.multiaccount_bot.job.take() {
            if matches!(job.work, Work::Follow) { self.agent_cancel_navigation(); }
            else { self.agent_cancel("baritone stopped"); }
        }
        self.baritone_report(line("starling.baritone.stopped", None));
    }

    pub(in crate::game) fn baritone_busy(&self) -> bool {
        self.client.multiaccount_bot.job.is_some() || self.client.multiaccount_bot.follow.is_some()
            || !self.client.multiaccount_bot.pending.is_empty() || self.agent_busy()
    }

    pub(in crate::game) fn take_baritone_reports(&mut self) -> Vec<Text> {
        std::mem::take(&mut self.client.multiaccount_bot.reports)
    }

    /// Stop before advancing input when a reconnect replaces the target session.
    pub(in crate::game) fn guard_baritone_session(&mut self) {
        let session = self.client.remote.as_ref().map(|remote| remote.session.serial());
        if self.client.multiaccount_bot.job.as_ref().is_some_and(|job| job.session != session)
            || self.client.multiaccount_bot.follow.as_ref().is_some_and(|follow| follow.session != session)
        {
            if let Some(job) = self.client.multiaccount_bot.job.take() {
                if matches!(job.work, Work::Follow) { self.agent_cancel_navigation(); }
                else { self.agent_cancel("baritone session changed"); }
            }
            self.client.multiaccount_bot.follow = None;
            self.baritone_report(line("starling.baritone.interrupted", None));
        }
    }

    /// Runs after advancing the agent, on this game's own event-loop turn.
    pub(in crate::game) fn advance_baritone(&mut self, event_loop: &dyn EventLoopCtl) {
        if let Some(job) = self.client.multiaccount_bot.job.take() {
            match job.reply.try_recv() {
                Ok(result) => {
                    let value: serde_json::Value = serde_json::from_str(&result).unwrap_or_default();
                    let success = value.get("error").is_none() && value.get("ok").and_then(|v| v.as_bool()) == Some(true);
                    match job.work {
                        Work::Follow => {
                            if let Some(follow) = &mut self.client.multiaccount_bot.follow {
                                if success { follow.failures = 0; } else { follow.failures = follow.failures.saturating_add(1); }
                            }
                        }
                        Work::Mine { block, left } if success && left > 1 => self.start_baritone_mine(block, left - 1, event_loop),
                        _ if success => self.baritone_report(line("starling.baritone.done", None)),
                        _ => self.baritone_report(line("starling.baritone.failed", Some(value.get("error").and_then(|v| v.as_str()).unwrap_or("unknown error").to_owned()))),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => self.client.multiaccount_bot.job = Some(job),
                Err(mpsc::TryRecvError::Disconnected) => self.baritone_report(line("starling.baritone.interrupted", None)),
            }
        }
        while let Some((session, command)) = self.client.multiaccount_bot.pending.pop_front() {
            let current = self.client.remote.as_ref().map(|remote| remote.session.serial());
            if session != current && !matches!(command, Command::Stop | Command::Status | Command::Help | Command::Invalid) {
                self.baritone_report(line("starling.baritone.interrupted", None));
                continue;
            }
            match command {
                Command::Help | Command::Invalid => self.baritone_report(line("starling.baritone.help", None)),
                Command::Status => {
                    let text = if self.client.multiaccount_bot.job.is_some() || self.client.multiaccount_bot.follow.is_some() {
                        line("starling.baritone.running", None)
                    } else {
                        self.client.multiaccount_bot.last.clone().unwrap_or_else(|| line("starling.baritone.idle", None))
                    };
                    self.baritone_report(text);
                }
                Command::Stop => {
                    self.client.multiaccount_bot.follow = None;
                    if let Some(job) = self.client.multiaccount_bot.job.take() {
                        if matches!(job.work, Work::Follow) { self.agent_cancel_navigation(); }
                        else { self.agent_cancel("baritone stopped"); }
                    }
                    self.baritone_report(line("starling.baritone.stopped", None));
                }
                Command::Follow(target) => {
                    let Some(name) = target else {
                        self.baritone_report(line("starling.baritone.follow_need_name", None));
                        continue;
                    };
                    let mut matches = self.remote_player_names().into_iter()
                        .filter(|(_, other)| other.eq_ignore_ascii_case(&name))
                        .filter_map(|(id, other)| self.remote_player_uuid(id).map(|uuid| (uuid, other)));
                    let first = matches.next();
                    let unique = matches.next().is_none();
                    if let Some((uuid, name)) = first.filter(|_| unique) {
                        self.start_follow(uuid, name);
                    } else {
                        self.baritone_report(line("starling.baritone.follow_unknown", Some(name)));
                    }
                }
                Command::FollowTarget { uuid, name } => self.start_follow(uuid, name),
                Command::MirrorTarget { .. } => self.baritone_report(line("starling.baritone.mirror_busy", None)),
                Command::Goto(pos) => {
                    if self.agent_busy() || self.client.multiaccount_bot.job.is_some() || self.client.multiaccount_bot.follow.is_some() {
                        self.baritone_report(line("starling.baritone.busy", None));
                        continue;
                    }
                    let command = format!("goto {} {} {} --timeout 300", pos[0], pos[1], pos[2]);
                    self.start_baritone_action(&command, Work::Goto, event_loop);
                }
                Command::Mine { block, count } => {
                    if self.agent_busy() || self.client.multiaccount_bot.job.is_some() || self.client.multiaccount_bot.follow.is_some() {
                        self.baritone_report(line("starling.baritone.busy", None));
                        continue;
                    }
                    self.start_baritone_mine(block, count, event_loop);
                }
            }
        }
        self.advance_follow(event_loop);
    }

    fn start_baritone_action(&mut self, command: &str, work: Work, event_loop: &dyn EventLoopCtl) {
        let (sender, receiver) = mpsc::channel();
        let words: Vec<_> = command.split_whitespace().collect();
        match self.agent_command(&words, command, &sender, event_loop) {
            Ok(agent::Handled::Deferred) => {
                let session = self.client.remote.as_ref().map(|remote| remote.session.serial());
                self.client.multiaccount_bot.job = Some(Job { reply: receiver, work, session });
                self.baritone_report(line("starling.baritone.started", Some(command.to_owned())));
            }
            Ok(_) => self.baritone_report(line("starling.baritone.interrupted", None)),
            Err(error) => self.baritone_report(line("starling.baritone.failed", Some(error.to_string()))),
        }
    }

    fn start_follow(&mut self, uuid: u128, name: String) {
        if self.agent_busy() || self.client.multiaccount_bot.job.is_some() || self.client.multiaccount_bot.follow.is_some() {
            self.baritone_report(line("starling.baritone.busy", None));
            return;
        }
        if self.client.remote.as_ref().is_none_or(|remote| remote.profile == uuid) {
            self.baritone_report(line("starling.baritone.follow_unknown", Some(name)));
            return;
        }
        let session = self.client.remote.as_ref().map(|remote| remote.session.serial());
        self.client.multiaccount_bot.follow = Some(Follow { uuid, name: name.clone(), session, policy: Policy::new(Instant::now()), failures: 0, waiting_for_chunks: false });
        self.baritone_report(line("starling.baritone.follow_started", Some(name)));
    }

    /// Stop only the path task owned by follow, never another agent action.
    fn stop_follow_motion(&mut self) {
        if self.client.multiaccount_bot.job.as_ref().is_some_and(|job| matches!(job.work, Work::Follow)) {
            self.client.multiaccount_bot.job = None;
            self.agent_cancel_navigation();
        }
    }

    fn follow_position(&self, uuid: u128) -> Option<[f64; 3]> {
        let remote = self.client.remote.as_ref()?;
        // A UUID, not a display name or another account's coordinates: only this
        // session's own loaded entity proves the player is in the same world.
        let mut ids = remote.level_players.iter().filter_map(|(id, player)| (*player == uuid).then_some(*id as u32));
        let id = ids.next()?;
        if ids.next().is_some() { return None; }
        let mob = self.common.entities.mobs.iter().find(|mob| mob.core.id == id && !mob.removed && &*mob.kind.id == "minecraft:player")?;
        Some([mob.core.position.x, mob.core.position.y, mob.core.position.z])
    }

    /// Only players whose entities this clone currently tracks can be selected.
    pub(in crate::game) fn follow_candidates(&self) -> Vec<(u128, String)> {
        let mut players: Vec<_> = self.remote_player_names().into_iter().filter_map(|(id, name)| {
            let uuid = self.remote_player_uuid(id)?;
            self.follow_position(uuid)?;
            Some((uuid, name))
        }).collect();
        players.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
        players.dedup_by_key(|player| player.0);
        players.truncate(100);
        players
    }

    pub(in crate::game) fn valid_follow_candidate(&self, session: u64, uuid: u128, name: &str) -> bool {
        self.client.remote.as_ref().is_some_and(|remote| remote.session.serial() == session)
            && self.follow_candidates().iter().any(|(id, other)| *id == uuid && other == name)
    }

    /// A connection is ready only after the load handshake and lit local chunk.
    pub(in crate::game) fn remote_movement_ready(&self) -> bool {
        let Some(remote) = self.client.remote.as_ref() else { return false; };
        let Some(player) = self.common.player.as_ref() else { return false; };
        remote.loaded_sent && !remote.level_load.is_active()
            && self.client.streaming.is_lit((player.position.x.floor() as i32) >> 4,
                                            (player.position.z.floor() as i32) >> 4)
    }

    fn advance_follow(&mut self, event_loop: &dyn EventLoopCtl) {
        let Some(mut follow) = self.client.multiaccount_bot.follow.take() else { return };
        if self.client.title.0.is_some() || self.common.player.is_none() || self.client.screen != Screen::Playing
            || self.dialog_open() || self.client.book.is_some() || self.client.sign_edit.is_some()
        {
            self.stop_follow_motion();
            self.baritone_report(line("starling.baritone.follow_interrupted", Some(follow.name)));
            return;
        }
        // A spawned player is shown as online before the loading handshake and
        // current chunk are necessarily ready. Do not burn path retries, retain
        // movement keys, or count a missing target while the world is loading.
        if self.client.remote.is_some() && !self.remote_movement_ready() {
            self.stop_follow_motion();
            follow.policy = Policy::new(Instant::now());
            if !follow.waiting_for_chunks {
                self.baritone_report(line("starling.baritone.waiting_chunks", None));
                follow.waiting_for_chunks = true;
            }
            self.client.multiaccount_bot.follow = Some(follow);
            return;
        }
        follow.waiting_for_chunks = false;
        if follow.failures >= 6 {
            self.stop_follow_motion();
            self.baritone_report(line("starling.baritone.follow_unreachable", Some(follow.name)));
            return;
        }
        // Other agent users cannot take over while a follow is waiting near its target.
        if self.agent_busy() && self.client.multiaccount_bot.job.is_none() {
            self.baritone_report(line("starling.baritone.busy", None));
            return;
        }
        let player = self.common.player.as_ref().expect("checked above");
        let own = [player.position.x, player.position.y, player.position.z];
        let target = self.follow_position(follow.uuid);
        let moving = self.client.multiaccount_bot.job.is_some();
        match follow.policy.step(Instant::now(), own, target, moving) {
            Decision::Wait => {}
            Decision::Pause { announce } => {
                self.stop_follow_motion();
                if announce { self.baritone_report(line("starling.baritone.follow_waiting", Some(follow.name.clone()))); }
            }
            Decision::Stuck => {
                self.stop_follow_motion();
                self.baritone_report(line("starling.baritone.follow_unreachable", Some(follow.name)));
                return;
            }
            Decision::Lost => {
                self.stop_follow_motion();
                self.baritone_report(line("starling.baritone.follow_lost", Some(follow.name)));
                return;
            }
            Decision::Repath(pos) => {
                self.stop_follow_motion();
                // Decimal coordinates are exact, not shifted by the goto parser's block-centering.
                let command = format!("goto {:.3} {:.3} {:.3} --near 2.0 --sprint --timeout 30", pos[0], pos[1], pos[2]);
                let words: Vec<_> = command.split_whitespace().collect();
                let (sender, receiver) = mpsc::channel();
                match self.agent_command(&words, &command, &sender, event_loop) {
                    Ok(agent::Handled::Deferred) => self.client.multiaccount_bot.job = Some(Job { reply: receiver, work: Work::Follow, session: follow.session }),
                    _ => {
                        follow.failures = follow.failures.saturating_add(1);
                        if follow.failures == 1 { self.baritone_report(line("starling.baritone.follow_retry", Some(follow.name.clone()))); }
                    }
                }
            }
        }
        self.client.multiaccount_bot.follow = Some(follow);
    }

    /// First version: mine one *visible, in-reach* loaded block at a time. No blind tunnelling,
    /// block placement, tool selection, or exploration; a blocked target fails safely.
    fn start_baritone_mine(&mut self, block: String, left: u8, event_loop: &dyn EventLoopCtl) {
        let Some(p) = self.common.player.as_ref().map(|p| [p.position.x, p.position.y, p.position.z]) else {
            self.baritone_report(line("starling.baritone.no_block", Some(block)));
            return;
        };
        let center = p.map(|v| v.floor() as i32);
        let mut candidates = Vec::new();
        for y in (center[1] - 4).max(self.common.world.bottom_y())..=(center[1] + 5).min(self.common.world.top_y() - 1) {
            for z in center[2] - 4..=center[2] + 4 {
                for x in center[0] - 4..=center[0] + 4 {
                    if !self.common.world.chunks.contains_key(&(x >> 4, z >> 4)) { continue; }
                    let state = self.common.world.block(x, y, z);
                    if &*self.common.res.facts().get(state).name == block.as_str() {
                        let distance = (f64::from(x) + 0.5 - p[0]).powi(2)
                            + (f64::from(y) + 0.5 - (p[1] + 1.6)).powi(2)
                            + (f64::from(z) + 0.5 - p[2]).powi(2);
                        candidates.push((distance, [x, y, z]));
                    }
                }
            }
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Try each candidate through the executor's actual raycast/reach validation.
        for (_, pos) in candidates {
            let command = format!("break {} {} {} --timeout 30", pos[0], pos[1], pos[2]);
            let (sender, receiver) = mpsc::channel();
            let words: Vec<_> = command.split_whitespace().collect();
            match self.agent_command(&words, &command, &sender, event_loop) {
                Ok(agent::Handled::Deferred) => {
                    let session = self.client.remote.as_ref().map(|remote| remote.session.serial());
                    self.client.multiaccount_bot.job = Some(Job { reply: receiver, work: Work::Mine { block: block.clone(), left }, session });
                    self.baritone_report(line("starling.baritone.started", Some(command)));
                    return;
                }
                _ => continue,
            }
        }
        self.baritone_report(line("starling.baritone.no_block", Some(block)));
    }
}
