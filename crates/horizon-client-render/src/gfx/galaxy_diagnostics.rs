//! Opt-in, low-frequency, local-only renderer measurements. Never records world, player,
//! server, chat or account data; the file is bounded and never uploaded by this module.
use super::galaxy_a16;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(10);
const MAX_SAMPLES: usize = 4096;
const MAX_FILE: u64 = 512 * 1024;
const REASONS: [&str; 9] = ["device_unsupported", "pipeline_unavailable", "hdr", "flat", "gpu_culling", "occlusion", "native_pack", "shader_pack", "post_pack"];

#[derive(Clone, Copy, Default)]
pub(super) struct Frame {
    pub conditions: galaxy_a16::Frame,
    pub device_supported: bool,
    pub pipeline_available: bool,
    pub galaxy_active: bool,
    pub requested_lite: bool,
    pub lite_active: bool,
    pub settled_active: bool,
    pub solid_draws: u32,
    pub world_size: [u32; 2],
}

#[derive(Default)]
pub(super) struct Recorder {
    start: Option<Instant>,
    selected: bool,
    requested_lite: bool,
    lite: u64,
    frames: Vec<f32>,
    cpu_sum: f64,
    encode_sum: f64,
    wait_sum: f64,
    gpu_sum: f64,
    gpu_count: u64,
    active: u64,
    settled: u64,
    empty: u64,
    reasons: [u64; 9],
    warned: bool,
}

impl Recorder {
    fn reset_window(&mut self) {
        self.start = None;
        self.frames.clear();
        self.cpu_sum = 0.0;
        self.encode_sum = 0.0;
        self.wait_sum = 0.0;
        self.gpu_sum = 0.0;
        self.gpu_count = 0;
        self.active = 0;
        self.lite = 0;
        self.settled = 0;
        self.empty = 0;
        self.reasons = [0; 9];
    }

    /// Counts a successfully displayed world frame. GPU queries are asynchronous and may
    /// describe older frames; they are only window averages, never attributed to a single path.
    fn add(&mut self, now: Instant, f: Frame, elapsed: Duration, cpu: Duration, encode: Duration, wait: Duration, gpu: &[f32]) -> bool {
        if self.start.is_some()
            && (self.selected != f.conditions.selected || self.requested_lite != f.requested_lite)
        {
            self.reset_window();
        }
        if self.start.is_none() {
            self.start = Some(now);
            self.selected = f.conditions.selected;
            self.requested_lite = f.requested_lite;
        }
        // Bound memory even on an uncapped device; stop the window at the cap.
        self.frames.push(elapsed.as_secs_f32() * 1000.0);
        self.cpu_sum += cpu.as_secs_f64() * 1000.0;
        self.encode_sum += encode.as_secs_f64() * 1000.0;
        self.wait_sum += wait.as_secs_f64() * 1000.0;
        for &value in gpu {
            if value.is_finite() && value >= 0.0 {
                self.gpu_sum += f64::from(value);
                self.gpu_count += 1;
            }
        }
        self.active += u64::from(f.galaxy_active && f.solid_draws > 0);
        self.lite += u64::from(f.lite_active && f.solid_draws > 0);
        self.settled += u64::from(f.settled_active && f.solid_draws > 0);
        self.empty += u64::from(f.solid_draws == 0);
        if f.conditions.selected && f.solid_draws > 0 && !f.galaxy_active {
            let c = f.conditions;
            let reasons = [!f.device_supported, f.device_supported && !f.pipeline_available,
                c.hdr, c.flat, c.gpu_culling, c.occlusion, c.native_pack, c.shader_pack, c.post_pack];
            for (count, reason) in self.reasons.iter_mut().zip(reasons) {
                *count += u64::from(reason);
            }
        }
        now.duration_since(self.start.unwrap()) >= WINDOW || self.frames.len() >= MAX_SAMPLES
    }

    fn summary(&mut self) -> serde_json::Value {
        let count = self.frames.len();
        let total: f64 = self.frames.iter().map(|&x| f64::from(x)).sum();
        self.frames.sort_by(|a, b| a.total_cmp(b));
        let p95 = self.frames[(count - 1) * 95 / 100];
        let p99 = self.frames[(count - 1) * 99 / 100];
        let reasons: serde_json::Map<String, serde_json::Value> = REASONS.iter().zip(self.reasons)
            .map(|(key, value)| ((*key).to_owned(), value.into())).collect();
        serde_json::json!({
            "frames":count, "fps":if total > 0.0 { Some(count as f64 * 1000.0 / total) } else { None },
            "frame_ms_p95":p95, "frame_ms_p99":p99,
            "cpu_frame_ms_avg":self.cpu_sum / count as f64,
            "cpu_encode_ms_avg":self.encode_sum / count as f64,
            "wait_ms_avg":self.wait_sum / count as f64,
            "gpu_frame_ms_avg":(self.gpu_count > 0).then(|| self.gpu_sum / self.gpu_count as f64),
            "gpu_samples":self.gpu_count,
            "selected": if self.requested_lite { "gles_lite" } else if self.selected { "galaxy_a16" } else { "standard" },
            "gles_lite_active_frames": self.lite,
            "galaxy_active_frames":self.active, "standard_settled_frames":self.settled,
            "no_solid_draw_frames":self.empty, "fallback_reasons":reasons
        })
    }

    pub(super) fn observe(&mut self, enabled: bool, playing: bool, frame: Frame, elapsed: Duration, cpu: Duration, encode: Duration, wait: Duration, gpu: &[f32], context: impl FnOnce() -> serde_json::Value) {
        if !enabled || !playing || elapsed.is_zero() || elapsed > Duration::from_secs(5) {
            self.reset_window();
            if !enabled { self.warned = false; }
            return;
        }
        if self.add(Instant::now(), frame, elapsed, cpu, encode, wait, gpu) {
            let record = serde_json::json!({"schema":1, "timestamp":chrono::Local::now().to_rfc3339(), "sample":self.summary(), "context":context()});
            if let Err(error) = append(&crate::logging::player_dir().join("logs/render-diagnostics.jsonl"), &record) {
                if !self.warned { log::warn!("Render diagnostics: could not write local file: {error}"); self.warned = true; }
            } else { self.warned = false; }
            self.reset_window();
        }
    }
}

fn append(path: &std::path::Path, record: &serde_json::Value) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    let line = format!("{record}\n");
    // One short record every window; discard old data instead of growing without bound.
    let truncate = std::fs::metadata(path).map_or(false, |m| m.len().saturating_add(line.len() as u64) > MAX_FILE);
    let mut file = std::fs::OpenOptions::new().create(true).write(true).append(!truncate).truncate(truncate).open(path)?;
    file.write_all(line.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn galaxy_diagnostics_disabled_or_not_playing_never_writes() {
        let mut r = Recorder::default();
        for (enabled, playing) in [(false, true), (true, false)] {
            r.observe(enabled, playing, Frame::default(), Duration::from_millis(16),
                Duration::ZERO, Duration::ZERO, Duration::ZERO, &[], || panic!("must not log"));
            assert!(r.frames.is_empty());
        }
    }

    #[test]
    fn diagnostics_distinguish_automatic_lite_from_an_explicit_switch() {
        let now = Instant::now();
        let mut r = Recorder::default();
        let mut frame = Frame {
            lite_active: true,
            solid_draws: 1,
            ..Frame::default()
        };
        let mut sample = |f| {
            r.add(
                now,
                f,
                Duration::from_millis(20),
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
                &[],
            );
            r.summary()
        };
        let automatic = sample(frame);
        assert_eq!(automatic["selected"], "standard");
        assert_eq!(automatic["gles_lite_active_frames"], 1);
        frame.requested_lite = true;
        frame.solid_draws = 0;
        let switched = sample(frame);
        assert_eq!(switched["selected"], "gles_lite");
        assert_eq!(switched["frames"], 1);
        assert_eq!(switched["gles_lite_active_frames"], 0);
    }

    #[test]
    fn galaxy_diagnostics_counts_paths_and_reasons_without_inventing_gpu_times() {
        let mut r = Recorder::default();
        let now = Instant::now();
        let mut frame = Frame { conditions: galaxy_a16::Frame { selected: true, ..Default::default() }, device_supported: true, pipeline_available: true, galaxy_active: true, solid_draws: 1, ..Default::default() };
        assert!(!r.add(now, frame, Duration::from_millis(20), Duration::from_millis(5), Duration::from_millis(2), Duration::from_millis(3), &[]));
        frame.galaxy_active = false;
        frame.conditions.hdr = true;
        frame.conditions.flat = true;
        assert!(r.add(now + WINDOW, frame, Duration::from_millis(20), Duration::from_millis(5), Duration::from_millis(2), Duration::from_millis(3), &[]));
        let v = r.summary();
        assert_eq!(v["frames"], 2);
        assert!((v["fps"].as_f64().unwrap() - 50.0).abs() < 0.001);
        assert_eq!(v["galaxy_active_frames"], 1);
        assert_eq!(v["fallback_reasons"]["hdr"], 1);
        assert_eq!(v["fallback_reasons"]["flat"], 1);
        assert!(v["gpu_frame_ms_avg"].is_null());
        frame.conditions.selected = false;
        r.add(now + WINDOW, frame, Duration::from_millis(25), Duration::ZERO, Duration::ZERO, Duration::ZERO, &[7.0]);
        let v = r.summary();
        assert_eq!(v["frames"], 1);
        assert_eq!(v["selected"], "standard");
        assert_eq!(v["gpu_frame_ms_avg"], 7.0);
    }
}
