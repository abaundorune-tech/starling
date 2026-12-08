//! Explicit per-account automation. It uses the game's existing player-action executor;
//! it never relays another account's input or sends these commands to the server.
use super::{agent, event_loop::EventLoopCtl, Game};
use horizon_client::text::Text;
use std::{collections::VecDeque, sync::mpsc::{self, Receiver}};

use super::baritone_commands::Command;

struct Job {
    reply: Receiver<String>,
    work: Work,
    session: Option<u64>,
}
enum Work {
    Goto,
    Mine { block: String, left: u8 },
}

#[derive(Default)]
pub(super) struct Baritone {
    pending: VecDeque<(Option<u64>, Command)>,
    job: Option<Job>,
    last: Option<Text>,
    /// Results from a headless account are delivered to the visible account by Split.
    reports: Vec<Text>,
}

fn line(key: &str, argument: Option<String>) -> Text {
    let args: Vec<_> = argument.into_iter().map(Text::literal).collect();
    Text::translate(key, &args)
}

impl Game<'_> {
    pub(super) fn baritone_queue(&mut self, command: Command) {
        if self.baritone.pending.len() >= 8 {
            self.baritone_report(line("starling.baritone.queue_full", None));
        } else {
            let session = self.remote.as_ref().map(|remote| remote.session.serial());
            self.baritone.pending.push_back((session, command));
        }
    }

    pub(super) fn baritone_report(&mut self, text: Text) {
        self.baritone.last = Some(text.clone());
        if self.window.is_some() && !self.options.headless {
            self.chat_line(text);
        } else if self.baritone.reports.len() < 32 {
            self.baritone.reports.push(text);
        }
    }

    pub(super) fn baritone_busy(&self) -> bool {
        self.baritone.job.is_some() || !self.baritone.pending.is_empty() || self.agent_busy()
    }

    pub(super) fn take_baritone_reports(&mut self) -> Vec<Text> {
        std::mem::take(&mut self.baritone.reports)
    }

    /// Stop before advancing input when a reconnect replaces the target session.
    pub(super) fn guard_baritone_session(&mut self) {
        let session = self.remote.as_ref().map(|remote| remote.session.serial());
        if self.baritone.job.as_ref().is_some_and(|job| job.session != session) {
            self.baritone.job = None;
            self.agent_cancel("baritone session changed");
            self.baritone_report(line("starling.baritone.interrupted", None));
        }
    }

    /// Runs after advancing the agent, on this game's own event-loop turn.
    pub(super) fn advance_baritone(&mut self, event_loop: &dyn EventLoopCtl) {
        if let Some(job) = self.baritone.job.take() {
            match job.reply.try_recv() {
                Ok(result) => {
                    let value: serde_json::Value = serde_json::from_str(&result).unwrap_or_default();
                    if value.get("error").is_some() || value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                        self.baritone_report(line("starling.baritone.failed", Some(value.get("error").and_then(|v| v.as_str()).unwrap_or("unknown error").to_owned())));
                    } else {
                        match job.work {
                            Work::Mine { block, left } if left > 1 => self.start_baritone_mine(block, left - 1, event_loop),
                            _ => self.baritone_report(line("starling.baritone.done", None)),
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => self.baritone.job = Some(job),
                Err(mpsc::TryRecvError::Disconnected) => self.baritone_report(line("starling.baritone.interrupted", None)),
            }
        }
        while let Some((session, command)) = self.baritone.pending.pop_front() {
            let current = self.remote.as_ref().map(|remote| remote.session.serial());
            if session != current && !matches!(command, Command::Stop | Command::Status | Command::Help | Command::Invalid) {
                self.baritone_report(line("starling.baritone.interrupted", None));
                continue;
            }
            match command {
                Command::Help | Command::Invalid => self.baritone_report(line("starling.baritone.help", None)),
                Command::Status => {
                    let text = if self.baritone.job.is_some() {
                        line("starling.baritone.running", None)
                    } else {
                        self.baritone.last.clone().unwrap_or_else(|| line("starling.baritone.idle", None))
                    };
                    self.baritone_report(text);
                }
                Command::Stop => {
                    if self.baritone.job.take().is_some() {
                        self.agent_cancel("baritone stopped");
                    }
                    self.baritone_report(line("starling.baritone.stopped", None));
                }
                Command::Follow(_) | Command::FollowTarget { .. } => {
                    self.baritone_report(line("starling.baritone.follow_need_name", None));
                }
                Command::Goto(pos) => {
                    if self.agent_busy() || self.baritone.job.is_some() {
                        self.baritone_report(line("starling.baritone.busy", None));
                        continue;
                    }
                    let command = format!("goto {} {} {} --timeout 300", pos[0], pos[1], pos[2]);
                    self.start_baritone_action(&command, Work::Goto, event_loop);
                }
                Command::Mine { block, count } => {
                    if self.agent_busy() || self.baritone.job.is_some() {
                        self.baritone_report(line("starling.baritone.busy", None));
                        continue;
                    }
                    self.start_baritone_mine(block, count, event_loop);
                }
            }
        }
    }

    fn start_baritone_action(&mut self, command: &str, work: Work, event_loop: &dyn EventLoopCtl) {
        let (sender, receiver) = mpsc::channel();
        let words: Vec<_> = command.split_whitespace().collect();
        match self.agent_command(&words, command, &sender, event_loop) {
            Ok(agent::Handled::Deferred) => {
                let session = self.remote.as_ref().map(|remote| remote.session.serial());
                self.baritone.job = Some(Job { reply: receiver, work, session });
                self.baritone_report(line("starling.baritone.started", Some(command.to_owned())));
            }
            Ok(_) => self.baritone_report(line("starling.baritone.interrupted", None)),
            Err(error) => self.baritone_report(line("starling.baritone.failed", Some(error.to_string()))),
        }
    }

    /// First version: mine one *visible, in-reach* loaded block at a time. No blind tunnelling,
    /// block placement, tool selection, or exploration; a blocked target fails safely.
    fn start_baritone_mine(&mut self, block: String, left: u8, event_loop: &dyn EventLoopCtl) {
        let Some(p) = self.player.as_ref().map(|p| [p.position.x, p.position.y, p.position.z]) else {
            self.baritone_report(line("starling.baritone.no_block", Some(block)));
            return;
        };
        let center = p.map(|v| v.floor() as i32);
        let mut candidates = Vec::new();
        for y in (center[1] - 4).max(self.world.bottom_y())..=(center[1] + 5).min(self.world.top_y() - 1) {
            for z in center[2] - 4..=center[2] + 4 {
                for x in center[0] - 4..=center[0] + 4 {
                    if !self.world.chunks.contains_key(&(x >> 4, z >> 4)) { continue; }
                    let state = self.world.block(x, y, z);
                    if &*self.res.facts().get(state).name == block.as_str() {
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
                    let session = self.remote.as_ref().map(|remote| remote.session.serial());
                    self.baritone.job = Some(Job { reply: receiver, work: Work::Mine { block: block.clone(), left }, session });
                    self.baritone_report(line("starling.baritone.started", Some(command)));
                    return;
                }
                _ => continue,
            }
        }
        self.baritone_report(line("starling.baritone.no_block", Some(block)));
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{native_entity_refs::tests::with_client_game, Screen};
    use horizon_client::{chunk::Chunk, held::Source, motion::PlayerMotion};
    use horizon_core::geometry::Vec3;
    use std::{sync::Arc, time::Instant};
    use winit::keyboard::KeyCode;

    #[test]
    #[ignore = "daily"]
    fn headless_goto_and_stop_use_and_release_only_the_target_games_input() {
        with_client_game(|game| {
            game.title = None;
            game.screen = Screen::Playing;
            game.options.headless = true;
            game.options.split_guest = true;
            game.world.chunks.insert((0, 0), Arc::new(Chunk::with_layout(0, 0, game.world.layout())));
            let stone = game.pack.assets.registry.default_state("minecraft:stone").unwrap();
            for x in 0..4 { for z in 0..8 { game.world.set(x, 63, z, stone).unwrap(); } }
            let mut player = PlayerMotion::new(game.motion, Vec3::new(1.5, 64.0, 1.5)).unwrap();
            player.ground.on_ground = true;
            game.player = Some(player);
            let event_loop = super::super::headless::HeadlessLoop::new(Instant::now());
            game.baritone_queue(Command::Goto([1, 64, 5]));
            game.advance_baritone(&event_loop);
            assert!(game.agent_busy());
            game.advance_agent();
            assert!(game.keys.held_by(&KeyCode::KeyW, Source::Agent));
            game.baritone_queue(Command::Stop);
            game.advance_baritone(&event_loop);
            assert!(!game.agent_busy());
            assert!(!game.keys.held_by(&KeyCode::KeyW, Source::Agent));
        });
    }
}
