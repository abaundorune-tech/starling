//! Guards a background preparation against cancellation and resource-pack reloads.
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(super) struct Preparation {
    generation: u64,
    cancelled: Arc<AtomicBool>,
}

impl Preparation {
    pub(super) fn new(generation: u64) -> Self {
        Self {
            generation,
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(super) fn cancellation(&self) -> Arc<AtomicBool> {
        self.cancelled.clone()
    }

    pub(super) fn compatible(&self, generation: u64, reloading: bool) -> bool {
        !self.cancelled.load(Ordering::Acquire) && !reloading && self.generation == generation
    }
}

impl Drop for Preparation {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preparation_only_matches_its_unchanged_pack() {
        let preparation = Preparation::new(5);
        assert!(preparation.compatible(5, false));
        assert!(!preparation.compatible(6, false));
        assert!(!preparation.compatible(5, true));
    }

    #[test]
    fn cancellation_is_visible_to_a_running_worker() {
        let preparation = Preparation::new(5);
        let signal = preparation.cancellation();
        let (resume, wait) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            wait.recv().unwrap();
            signal.load(Ordering::Acquire)
        });
        drop(preparation);
        resume.send(()).unwrap();
        assert!(worker.join().unwrap());
    }

    #[test]
    fn dropping_preparation_signals_worker() {
        let preparation = Preparation::new(5);
        let signal = preparation.cancellation();
        assert!(!signal.load(Ordering::Acquire));
        drop(preparation);
        assert!(signal.load(Ordering::Acquire));
    }
}
