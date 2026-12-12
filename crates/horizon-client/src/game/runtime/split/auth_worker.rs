//! Bound background-account authorization to one worker, even after cancellation.
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Releases the slot on completion or panic. Dropping an auth result receiver cannot
/// cancel network I/O already in progress, so the slot must outlive that receiver.
pub(super) struct WorkerPermit(Arc<AtomicBool>);

impl WorkerPermit {
    pub(super) fn acquire(running: &Arc<AtomicBool>) -> Option<Self> {
        running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Self(running.clone()))
    }
}

impl Drop for WorkerPermit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_worker_can_hold_the_permit() {
        let running = Arc::new(AtomicBool::new(false));
        let permit = WorkerPermit::acquire(&running).expect("first worker");
        assert!(WorkerPermit::acquire(&running).is_none());
        drop(permit);
        assert!(WorkerPermit::acquire(&running).is_some());
    }

    #[test]
    fn a_panicking_worker_releases_the_permit() {
        let running = Arc::new(AtomicBool::new(false));
        let permit = WorkerPermit::acquire(&running).unwrap();
        let worker = std::thread::spawn(move || {
            let _permit = permit;
            panic!("simulated failure");
        });
        assert!(worker.join().is_err());
        assert!(WorkerPermit::acquire(&running).is_some());
    }
}
