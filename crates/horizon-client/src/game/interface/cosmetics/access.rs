//! Account-bound access for cosmetics workers. Never resolve the process's selected account
//! from a worker: capture the game's identity, and invalidate queued work on seat reuse.
use std::collections::HashMap;
use std::sync::{
    Arc, Mutex, OnceLock, Weak,
    atomic::{AtomicBool, Ordering},
};

fn account_gate(key: Option<&str>) -> Arc<Mutex<()>> {
    static GATES: OnceLock<Mutex<HashMap<String, Weak<Mutex<()>>>>> = OnceLock::new();
    let Some(key) = key else {
        return Arc::new(Mutex::new(()));
    };
    let mut gates = GATES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    gates.retain(|_, gate| gate.strong_count() != 0);
    if let Some(gate) = gates.get(key).and_then(Weak::upgrade) {
        return gate;
    }
    let gate = Arc::new(Mutex::new(()));
    gates.insert(key.to_owned(), Arc::downgrade(&gate));
    gate
}

pub(super) struct Access<S> {
    key: Option<String>,
    session: Option<Arc<S>>,
    active: Arc<AtomicBool>,
    gate: Arc<Mutex<()>>,
}

impl<S> Default for Access<S> {
    fn default() -> Self {
        Self {
            key: None,
            session: None,
            active: Arc::new(AtomicBool::new(true)),
            gate: Arc::new(Mutex::new(())),
        }
    }
}

impl<S> Drop for Access<S> {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
    }
}

impl<S> Access<S> {
    pub(super) fn changed(&self, key: Option<&str>) -> bool {
        self.key.as_deref() != key
    }

    pub(super) fn set(&mut self, key: Option<String>, session: Option<Arc<S>>) {
        debug_assert_eq!(key.is_some(), session.is_some());
        debug_assert!(!self.changed(key.as_deref()));
        self.session = session;
    }

    /// Create a new identity binding after the old seat has been cleared.
    pub(super) fn new(key: Option<String>, session: Option<Arc<S>>) -> Self {
        debug_assert_eq!(key.is_some(), session.is_some());
        let gate = account_gate(key.as_deref());
        Self {
            key,
            session,
            active: Arc::new(AtomicBool::new(true)),
            gate,
        }
    }

    pub(super) fn session(&self) -> Option<&S> {
        self.session.as_deref()
    }

    pub(super) fn lease(&self) -> Option<Lease<S>> {
        Some(Lease {
            session: self.session.clone()?,
            active: self.active.clone(),
            gate: self.gate.clone(),
        })
    }
}

pub(super) struct Lease<S> {
    session: Arc<S>,
    active: Arc<AtomicBool>,
    gate: Arc<Mutex<()>>,
}

impl<S> Lease<S> {
    /// Serialize service sign-ins for one account. A stopped or replaced seat cannot start a
    /// queued request. An HTTP request already in progress cannot be interrupted here.
    pub(super) fn run<R>(&self, task: impl FnOnce(&S) -> R) -> Option<R> {
        if !self.active.load(Ordering::Acquire) {
            return None;
        }
        let _guard = self
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !self.active.load(Ordering::Acquire) {
            return None;
        }
        Some(task(&self.session))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_seat_cannot_start_authenticated_work() {
        let offline: Access<&str> = Access::default();
        assert!(offline.session().is_none());
        assert!(offline.lease().is_none());
        assert!(!offline.changed(None));
    }

    #[test]
    fn replaced_seat_cannot_start_its_old_queued_request() {
        let old = Access::new(Some("old".into()), Some(Arc::new("old-token")));
        let lease = old.lease().unwrap();
        drop(old);
        let new = Access::new(Some("new".into()), Some(Arc::new("new-token")));
        assert_eq!(lease.run(|token| *token), None);
        assert_eq!(new.lease().unwrap().run(|token| *token), Some("new-token"));
    }

    #[test]
    fn unchanged_identity_keeps_its_gate_and_uses_refreshed_session_for_new_work() {
        let mut access = Access::new(Some("id".into()), Some(Arc::new(1)));
        assert!(!access.changed(Some("id")));
        assert!(access.changed(Some("other")));
        let old = access.lease().unwrap();
        access.set(Some("id".into()), Some(Arc::new(2)));
        assert_eq!(old.run(|v| *v), Some(1));
        assert_eq!(access.lease().unwrap().run(|v| *v), Some(2));
    }

    #[test]
    fn seats_for_the_same_account_share_the_gate_even_after_replacement() {
        let old = Access::new(Some("shared".into()), Some(Arc::new(1)));
        let old_lease = old.lease().unwrap();
        drop(old);
        let new = Access::new(Some("shared".into()), Some(Arc::new(2)));
        let other = Access::new(Some("different".into()), Some(Arc::new(3)));
        assert!(Arc::ptr_eq(&old_lease.gate, &new.gate));
        assert!(!Arc::ptr_eq(&new.gate, &other.gate));
    }

    #[test]
    fn dropping_a_seat_cancels_work_waiting_on_its_gate() {
        let access = Access::new(Some("id".into()), Some(Arc::new(5)));
        let lease = access.lease().unwrap();
        let gate = access.gate.clone();
        let locked = gate.lock().unwrap();
        let (ready, wait) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            ready.send(()).unwrap();
            lease.run(|_| panic!("cancelled work ran"))
        });
        wait.recv().unwrap();
        drop(access);
        drop(locked);
        assert_eq!(worker.join().unwrap(), None::<()>);
    }
}
