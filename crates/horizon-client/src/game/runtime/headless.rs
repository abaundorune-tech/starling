//! `--headless` (#4951): a client with no display, no window and no renderer.
//!
//! winit's event loop needs a display server even when no window is shown, so a headless game
//! runs this loop instead. Each step is what winit's `about_to_wait` does (`Game::idle`: stop
//! requests, the closing save, world entry, the control socket), and `idle` runs the frame
//! (the client tick, nothing drawn) through the same `RedrawRequested` path a window's game
//! takes. Input comes only from the control socket (`horizon-ctl`), as synthetic window events.

use super::Game;
use super::event_loop::EventLoopCtl;
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use winit::event_loop::ControlFlow;

/// The client ticks at 20 Hz: one headless frame per tick avoids spending a core on frames
/// nobody sees. `Game`'s clock accounts for elapsed time when a step is late.
const FRAME: Duration = Duration::from_millis(50);

/// A nonblocking headless loop: one caller-owned step at a time, without sleeping or driving
/// the application's event loop. It can therefore be used alongside a visible game's loop.
/// It only schedules the existing game idle path; it does not itself create a helper session.
pub(super) struct HeadlessLoop {
    exit: Cell<bool>,
    flow: Cell<ControlFlow>,
    next: Instant,
}

impl EventLoopCtl for HeadlessLoop {
    fn exit(&self) {
        self.exit.set(true);
    }
    fn set_control_flow(&self, flow: ControlFlow) {
        self.flow.set(flow);
    }
}

impl HeadlessLoop {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            exit: Cell::new(false),
            flow: Cell::new(ControlFlow::Poll),
            next: now,
        }
    }

    /// Run at most one due step, returning the next deadline or `None` after exit. A late
    /// frame is not followed by a burst of missed frames; the game's own tick clock catches up.
    pub(super) fn step(
        &mut self,
        now: Instant,
        idle: impl FnOnce(&dyn EventLoopCtl),
    ) -> Option<Instant> {
        if self.exit.get() {
            return None;
        }
        if now < self.next {
            return Some(self.next);
        }
        self.flow.set(ControlFlow::Poll);
        idle(self);
        if self.exit.get() {
            return None;
        }
        self.next = match self.flow.get() {
            ControlFlow::WaitUntil(at) => at,
            ControlFlow::Poll | ControlFlow::Wait => now + FRAME,
        };
        Some(self.next)
    }
}

impl Game<'_> {
    /// Runs the game until it asks to stop (`horizon-ctl quit`, a signal, an error), then
    /// saves as a window's game does when its loop ends.
    pub(super) fn run_headless(&mut self) {
        let started = Instant::now();
        let mut ctl = HeadlessLoop::new(started);
        self.previous = started;
        while let Some(next) = ctl.step(Instant::now(), |event_loop| self.idle(event_loop)) {
            if let Some(wait) = next.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
        }
        self.shut_down();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_nonblocking_and_do_not_run_before_the_deadline() {
        let now = Instant::now();
        let mut ctl = HeadlessLoop::new(now);
        let mut steps = 0;
        assert_eq!(ctl.step(now, |_| steps += 1), Some(now + FRAME));
        assert_eq!(ctl.step(now + FRAME / 2, |_| steps += 1), Some(now + FRAME));
        assert_eq!(steps, 1);
        assert_eq!(ctl.step(now + FRAME, |_| steps += 1), Some(now + FRAME * 2));
        assert_eq!(steps, 2);
    }

    #[test]
    fn a_late_frame_is_not_followed_by_a_burst() {
        let now = Instant::now();
        let mut ctl = HeadlessLoop::new(now);
        let late = now + Duration::from_secs(2);
        assert_eq!(ctl.step(late, |_| {}), Some(late + FRAME));
        assert_eq!(ctl.step(late, |_| panic!("not due")), Some(late + FRAME));
    }

    #[test]
    fn an_explicit_wakeup_and_exit_are_respected() {
        let now = Instant::now();
        let mut ctl = HeadlessLoop::new(now);
        let soon = now + Duration::from_millis(4);
        assert_eq!(
            ctl.step(now, |loop_ctl| loop_ctl
                .set_control_flow(ControlFlow::WaitUntil(soon))),
            Some(soon)
        );
        assert_eq!(ctl.step(soon, |loop_ctl| loop_ctl.exit()), None);
        assert_eq!(ctl.step(soon, |_| panic!("exited")), None);
    }
}
