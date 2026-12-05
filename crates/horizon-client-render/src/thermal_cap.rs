//! Thermal Cap: the world's frame cap follows how hot the phone is, so a long session settles at
//! a frame rate the phone can hold instead of running hot until the system throttles every core.
//!
//! A budget phone (a Galaxy A16: Helio G99 or Dimensity 6300, Mali-G57 MC2) holds 60 frames a
//! second for a few minutes, then Android throttles the CPU and the GPU and the frame rate falls
//! to whatever the throttled clocks give, with uneven frames on top. Drawing fewer frames before
//! that point costs the GPU and the render thread less heat, so the phone stays below the
//! throttling point and the frames stay even.
//!
//! The readings are Android's own (`system_stats::thermal_now`): the thermal status (AThermal,
//! Android 11) and the headroom forecast 10 s ahead (Android 12), where 1.0 is the point the
//! system starts to throttle. A device without either keeps the player's cap.
//!
//! Hotter readings lower the cap at once; cooler ones raise it a level at a time, only after they
//! have held for `COOL_HOLD_MS`, so the cap does not flap at a threshold. The headroom is read at
//! most every `POLL_MS`: Android answers NaN when it is asked more often than about once a second.
//! It only lowers the cap (`limit`), never raises the player's, and never changes what a frame
//! shows or the game's ticks.

use std::sync::Mutex;
use std::time::Instant;

/// Milliseconds between thermal readings.
pub const POLL_MS: u64 = 2_000;
/// Milliseconds cooler readings must hold before the cap rises a level.
pub const COOL_HOLD_MS: u64 = 30_000;
/// The frame cap of each level: none, warm, hot.
pub const LEVEL_CAPS: [i32; 3] = [i32::MAX, 45, 30];
/// Headroom from which a level applies (index 1: warm, 2: hot).
const HEADROOM: [f32; 3] = [0.0, 0.85, 0.95];
/// AThermalStatus from which a level applies: light (1) is warm, moderate (2) and above hot.
const STATUS: [i32; 3] = [0, 1, 2];

/// The level a single reading asks for: 0 cool, 1 warm, 2 hot.
pub fn level_of(status: Option<i32>, headroom: Option<f32>) -> usize {
    let by_status = status.map_or(0, |s| STATUS.iter().rposition(|&t| s >= t).unwrap_or(0));
    let by_headroom = headroom
        .filter(|h| h.is_finite())
        .map_or(0, |h| HEADROOM.iter().rposition(|&t| h >= t).unwrap_or(0));
    by_status.max(by_headroom)
}

/// The cap's state between readings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThermalCap {
    /// The level applied now.
    pub level: usize,
    /// When readings first asked for a lower level than `level`, in ms; None while they don't.
    cooler_since: Option<u64>,
}

impl ThermalCap {
    /// Takes a reading at `now_ms` and answers the level to apply.
    pub fn update(&mut self, wanted: usize, now_ms: u64) -> usize {
        let wanted = wanted.min(LEVEL_CAPS.len() - 1);
        if wanted >= self.level {
            // As hot or hotter: apply at once, and any cooling starts over.
            self.level = wanted;
            self.cooler_since = None;
        } else {
            let since = *self.cooler_since.get_or_insert(now_ms);
            if now_ms.saturating_sub(since) >= COOL_HOLD_MS {
                // Cooler for long enough: one level up, and the next step waits again.
                self.level -= 1;
                self.cooler_since = (wanted < self.level).then_some(now_ms);
            }
        }
        self.level
    }

    /// `limit` lowered to this level's cap.
    pub fn apply(&self, limit: i32) -> i32 {
        limit.min(LEVEL_CAPS[self.level])
    }
}

struct Governor {
    cap: ThermalCap,
    started: Instant,
    last_poll: Option<u64>,
}

static GOVERNOR: Mutex<Option<Governor>> = Mutex::new(None);

/// The frame cap with Thermal Cap applied: `limit` itself when the setting is off, outside a
/// world, or on a device that reports nothing.
pub fn limit(limit: i32, enabled: bool, in_world: bool) -> i32 {
    if !enabled || !in_world {
        return limit;
    }
    let Ok(mut guard) = GOVERNOR.lock() else {
        return limit;
    };
    let g = guard.get_or_insert_with(|| Governor {
        cap: ThermalCap::default(),
        started: Instant::now(),
        last_poll: None,
    });
    let now = g.started.elapsed().as_millis() as u64;
    if g.last_poll.is_none_or(|t| now.saturating_sub(t) >= POLL_MS) {
        g.last_poll = Some(now);
        let (status, headroom) = crate::system_stats::thermal_now();
        let before = g.cap.level;
        let after = g.cap.update(level_of(status, headroom), now);
        if after != before {
            log::info!(
                "Thermal Cap: level {before} -> {after} (status {status:?}, headroom {headroom:?}), cap {}",
                LEVEL_CAPS[after]
            );
        }
    }
    g.cap.apply(limit)
}

/// The level applied now (0 cool, 1 warm, 2 hot), for the Stats overlay.
pub fn current_level() -> usize {
    GOVERNOR
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|g| g.cap.level))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_map_to_levels() {
        assert_eq!(level_of(None, None), 0);
        assert_eq!(level_of(Some(0), Some(0.5)), 0);
        assert_eq!(level_of(Some(1), None), 1);
        assert_eq!(level_of(Some(2), None), 2);
        assert_eq!(level_of(Some(5), None), 2);
        assert_eq!(level_of(None, Some(0.84)), 0);
        assert_eq!(level_of(None, Some(0.85)), 1);
        assert_eq!(level_of(None, Some(0.97)), 2);
        assert_eq!(level_of(None, Some(f32::NAN)), 0);
        // The hotter of the two wins.
        assert_eq!(level_of(Some(1), Some(0.99)), 2);
        assert_eq!(level_of(Some(3), Some(0.1)), 2);
    }

    #[test]
    fn hotter_applies_at_once_cooler_waits() {
        let mut c = ThermalCap::default();
        assert_eq!(c.update(2, 0), 2);
        assert_eq!(c.apply(60), 30);
        // Cool readings: nothing changes before the hold has passed.
        assert_eq!(c.update(0, 1_000), 2);
        assert_eq!(c.update(0, 1_000 + COOL_HOLD_MS - 1), 2);
        // Then one level at a time.
        assert_eq!(c.update(0, 1_000 + COOL_HOLD_MS), 1);
        assert_eq!(c.apply(60), 45);
        assert_eq!(c.update(0, 1_000 + COOL_HOLD_MS + 10), 1);
        assert_eq!(c.update(0, 1_000 + 2 * COOL_HOLD_MS), 0);
        assert_eq!(c.apply(60), 60);
    }

    #[test]
    fn a_warm_reading_restarts_the_cooling() {
        let mut c = ThermalCap::default();
        c.update(2, 0);
        c.update(0, 1_000);
        // Hot again before the hold ends: the wait starts over.
        assert_eq!(c.update(2, 20_000), 2);
        assert_eq!(c.update(0, 25_000), 2);
        assert_eq!(c.update(0, 25_000 + COOL_HOLD_MS - 1), 2);
        assert_eq!(c.update(0, 25_000 + COOL_HOLD_MS), 1);
    }

    #[test]
    fn only_lowers_the_cap() {
        let mut c = ThermalCap::default();
        assert_eq!(c.apply(260), 260);
        c.update(1, 0);
        assert_eq!(c.apply(260), 45);
        assert_eq!(c.apply(30), 30);
        assert_eq!(c.apply(10), 10);
    }

    #[test]
    fn off_or_outside_a_world_keeps_the_limit() {
        assert_eq!(limit(90, false, true), 90);
        assert_eq!(limit(90, true, false), 90);
    }
}
