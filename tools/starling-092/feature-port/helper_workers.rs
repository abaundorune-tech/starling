//! Android helper threads survive a cancelled session. Keep only thread handles,
//! never queued senders, games or accounts. Poll on the window thread, never join.
use std::{
    io,
    sync::{Arc, Mutex, TryLockError},
    thread::{self, Builder, JoinHandle},
};

const LIMIT: usize = 64;
static JOBS: Registry = Registry(Mutex::new(Vec::new()));

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Reader,
    Resources,
}

enum Work {
    Task(Kind, JoinHandle<()>),
    Writer(Box<dyn Fn() -> bool + Send>),
}
impl Work {
    fn finished(&self) -> bool {
        match self {
            Self::Task(_, handle) => handle.is_finished(),
            Self::Writer(done) => done(),
        }
    }
}
struct Registry(Mutex<Vec<(usize, Work)>>);
impl Registry {
    fn live(&self) -> std::sync::MutexGuard<'_, Vec<(usize, Work)>> {
        let mut jobs = self.0.lock().unwrap_or_else(|e| e.into_inner());
        jobs.retain(|(_, job)| !job.finished());
        jobs
    }
    fn spawn(
        &self,
        seat: usize,
        kind: Kind,
        builder: Builder,
        run: impl FnOnce() + Send + 'static,
    ) -> io::Result<Option<JoinHandle<()>>> {
        // Host sessions still own their join handles and do not count against the limit.
        if seat == 0 {
            return builder.spawn(run).map(Some);
        }
        let mut jobs = self.live();
        // Admission and registration share one critical section. Count writers
        // left by previous transfers as well; each reader creates at most one.
        if kind == Kind::Reader
            && jobs
                .iter()
                .filter(|(_, w)| !matches!(w, Work::Task(Kind::Resources, _)))
                .count()
                >= LIMIT
        {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "helper network workers have not stopped",
            ));
        }
        if kind == Kind::Resources
            && jobs
                .iter()
                .any(|(_, w)| matches!(w, Work::Task(Kind::Resources, _)))
        {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "helper still loading resources",
            ));
        }
        let handle = builder.spawn(move || {
            crate::engine::set_seat(seat);
            run();
        })?;
        jobs.push((seat, Work::Task(kind, handle)));
        Ok(None)
    }
    fn busy(&self, seat: usize) -> bool {
        seat != 0 && self.live().iter().any(|(owner, _)| *owner == seat)
    }
}

pub fn spawn(
    seat: usize,
    kind: Kind,
    builder: Builder,
    run: impl FnOnce() + Send + 'static,
) -> io::Result<Option<JoinHandle<()>>> {
    JOBS.spawn(seat, kind, builder, run)
}
pub fn busy(seat: usize) -> bool {
    JOBS.busy(seat)
}
pub fn loading() -> bool {
    JOBS.live()
        .iter()
        .any(|(_, job)| matches!(job, Work::Task(Kind::Resources, _)))
}
pub fn draining() -> bool {
    !JOBS.live().is_empty()
}

/// The output owner still needs to recover the physical writer in drain_and_take.
/// Share its handle, not Inner: retaining Inner would keep the queue open forever.
pub struct Writer<T>(Arc<Mutex<Option<JoinHandle<T>>>>);
impl<T: Send + 'static> Writer<T> {
    pub fn new(seat: usize, handle: JoinHandle<T>) -> Self {
        Self::watch(&JOBS, seat, handle)
    }
    fn watch(registry: &Registry, seat: usize, handle: JoinHandle<T>) -> Self {
        let slot = Arc::new(Mutex::new(Some(handle)));
        if seat != 0 {
            let observer = slot.clone();
            let finished = move || {
                let guard = match observer.try_lock() {
                    Ok(g) => g,
                    Err(TryLockError::WouldBlock) => return false,
                    Err(TryLockError::Poisoned(e)) => e.into_inner(),
                };
                guard.as_ref().is_none_or(JoinHandle::is_finished)
            };
            registry
                .live()
                .push((seat, Work::Writer(Box::new(finished))));
        }
        Self(slot)
    }
    pub fn join(&self) -> Option<thread::Result<T>> {
        // Only the existing explicit wait paths may join. Keep the lock across
        // join so polling cannot mistake a taken handle for a finished worker.
        let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let result = slot.take()?.join();
        drop(slot);
        Some(result)
    }
}
