//! Pure policy for following a moving player. Never mirrors input or performs interactions.
use std::time::{Duration, Instant};

const REPLAN_INTERVAL: Duration = Duration::from_millis(900);
const TARGET_LOST_TIMEOUT: Duration = Duration::from_secs(10);
const TARGET_MOVED: f64 = 2.5;
const STOP_DISTANCE: f64 = 2.2;
const RESUME_DISTANCE: f64 = 3.2;

#[derive(Debug, PartialEq)]
pub(in crate::game) enum Decision {
    /// Nothing to do; current movement, if any, continues.
    Wait,
    /// Release a running navigation action; announce only on first loss.
    Pause { announce: bool },
    /// Follow cannot safely continue without the target.
    Lost,
    /// An independently tracked lack of movement survives path replans.
    Stuck,
    /// Start a fresh walking-only path to this tracked position.
    Repath([f64; 3]),
}

pub(in crate::game) struct Policy {
    next_plan: Instant,
    planned: Option<[f64; 3]>,
    missing_since: Option<Instant>,
    waiting_near: bool,
    progress: Option<(Instant, [f64; 3])>,
}

impl Policy {
    pub(in crate::game) fn new(now: Instant) -> Self {
        Self { next_plan: now, planned: None, missing_since: None, waiting_near: false, progress: None }
    }

    pub(in crate::game) fn step(&mut self, now: Instant, own: [f64; 3], target: Option<[f64; 3]>, moving: bool) -> Decision {
        let target = target.filter(|p| p.iter().all(|v| v.is_finite()));
        let Some(target) = target else {
            let announce = self.missing_since.is_none();
            let since = *self.missing_since.get_or_insert(now);
            self.planned = None;
            self.waiting_near = false;
            self.progress = None;
            return if now.saturating_duration_since(since) >= TARGET_LOST_TIMEOUT {
                Decision::Lost
            } else { Decision::Pause { announce } };
        };
        self.missing_since = None;
        if !own.iter().all(|v| v.is_finite()) { return Decision::Pause { announce: false }; }
        let horiz = ((target[0] - own[0]).powi(2) + (target[2] - own[2]).powi(2)).sqrt();
        let vertical = (target[1] - own[1]).abs();
        let close = if self.waiting_near { RESUME_DISTANCE } else { STOP_DISTANCE };
        if horiz <= close && vertical <= 1.5 {
            self.waiting_near = true;
            self.planned = None;
            self.progress = None;
            return if moving { Decision::Pause { announce: false } } else { Decision::Wait };
        }
        self.waiting_near = false;
        if moving {
            match self.progress {
                Some((at, start)) => {
                    let moved = (0..3).map(|i| (own[i] - start[i]).powi(2)).sum::<f64>();
                    if moved >= 0.8 * 0.8 { self.progress = Some((now, own)); }
                    else if now.saturating_duration_since(at) >= Duration::from_secs(8) { return Decision::Stuck; }
                }
                None => self.progress = Some((now, own)),
            }
        } else {
            self.progress = None;
        }
        let changed = self.planned.is_none_or(|old| {
            (0..3).map(|i| (target[i] - old[i]).powi(2)).sum::<f64>() >= TARGET_MOVED * TARGET_MOVED
        });
        if now >= self.next_plan && (!moving || changed) {
            self.next_plan = now + REPLAN_INTERVAL;
            self.planned = Some(target);
            Decision::Repath(target)
        } else {
            Decision::Wait
        }
    }
}
