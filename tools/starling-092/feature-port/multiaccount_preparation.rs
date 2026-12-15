//! Guards a background preparation against cancellation and resource-pack reloads.
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(in crate::game) struct Preparation {
    generation: u64,
    cancelled: Arc<AtomicBool>,
}

impl Preparation {
    pub(in crate::game) fn new(generation: u64) -> Self {
        Self {
            generation,
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(in crate::game) fn cancellation(&self) -> Arc<AtomicBool> {
        self.cancelled.clone()
    }

    pub(in crate::game) fn compatible(&self, generation: u64, reloading: bool) -> bool {
        !self.cancelled.load(Ordering::Acquire) && !reloading && self.generation == generation
    }
}

impl Drop for Preparation {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
