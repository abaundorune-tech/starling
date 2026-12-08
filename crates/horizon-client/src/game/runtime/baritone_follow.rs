//! Pure policy for following a moving player. Never mirrors input or performs interactions.
use std::time::{Duration, Instant};

const REPLAN_INTERVAL: Duration = Duration::from_millis(900);
const TARGET_LOST_TIMEOUT: Duration = Duration::from_secs(10);
const TARGET_MOVED: f64 = 2.5;
const STOP_DISTANCE: f64 = 2.2;
const RESUME_DISTANCE: f64 = 3.2;

#[derive(Debug, PartialEq)]
pub(super) enum Decision {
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

pub(super) struct Policy {
    next_plan: Instant,
    planned: Option<[f64; 3]>,
    missing_since: Option<Instant>,
    waiting_near: bool,
    progress: Option<(Instant, [f64; 3])>,
}

impl Policy {
    pub(super) fn new(now: Instant) -> Self {
        Self { next_plan: now, planned: None, missing_since: None, waiting_near: false, progress: None }
    }

    pub(super) fn step(&mut self, now: Instant, own: [f64; 3], target: Option<[f64; 3]>, moving: bool) -> Decision {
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_moving_target_without_replanning_every_frame_and_stops_nearby() {
        let now = Instant::now();
        let mut p = Policy::new(now);
        let me = [0.0,64.0,0.0];
        assert_eq!(p.step(now, me, Some([6.0,64.0,0.0]), false), Decision::Repath([6.0,64.0,0.0]));
        assert_eq!(p.step(now + Duration::from_millis(400), me, Some([10.0,64.0,0.0]), true), Decision::Wait);
        assert_eq!(p.step(now + Duration::from_secs(1), me, Some([10.0,64.0,0.0]), true), Decision::Repath([10.0,64.0,0.0]));
        assert_eq!(p.step(now + Duration::from_secs(2), me, Some([2.0,64.0,0.0]), true), Decision::Pause { announce: false });
        assert_eq!(p.step(now + Duration::from_secs(3), me, Some([3.0,64.0,0.0]), false), Decision::Wait);
        assert_eq!(p.step(now + Duration::from_secs(4), me, Some([3.5,64.0,0.0]), false), Decision::Repath([3.5,64.0,0.0]));
    }
    #[test]
    fn disappearing_target_releases_input_then_stops_after_timeout_and_can_reappear() {
        let now = Instant::now();
        let mut p = Policy::new(now);
        assert_eq!(p.step(now, [0.0;3], None, true), Decision::Pause { announce: true });
        assert_eq!(p.step(now + Duration::from_secs(1), [0.0;3], None, false), Decision::Pause { announce: false });
        assert_eq!(p.step(now + Duration::from_secs(2), [0.0;3], Some([6.0,0.0,0.0]), false), Decision::Repath([6.0,0.0,0.0]));
        assert_eq!(p.step(now + Duration::from_secs(3), [0.0;3], None, true), Decision::Pause { announce: true });
        assert_eq!(p.step(now + Duration::from_secs(13), [0.0;3], None, false), Decision::Lost);
    }
    #[test]
    fn repeated_replans_do_not_hide_a_stuck_player() {
        let now = Instant::now();
        let mut p = Policy::new(now);
        let me = [0.0;3];
        assert!(matches!(p.step(now, me, Some([10.0,0.0,0.0]), false), Decision::Repath(_)));
        assert!(matches!(p.step(now + Duration::from_secs(1), me, Some([13.0,0.0,0.0]), true), Decision::Repath(_)));
        assert!(matches!(p.step(now + Duration::from_secs(5), me, Some([18.0,0.0,0.0]), true), Decision::Repath(_)));
        assert_eq!(p.step(now + Duration::from_secs(9), me, Some([22.0,0.0,0.0]), true), Decision::Stuck);
    }
    #[test]
    fn rejects_nonfinite_position_and_requires_vertical_proximity() {
        let now = Instant::now();
        let mut p = Policy::new(now);
        assert_eq!(p.step(now, [0.0;3], Some([f64::NAN,0.0,0.0]), true), Decision::Pause { announce: true });
        assert_eq!(p.step(now, [0.0;3], Some([0.0,5.0,0.0]), false), Decision::Repath([0.0,5.0,0.0]));
    }
}
