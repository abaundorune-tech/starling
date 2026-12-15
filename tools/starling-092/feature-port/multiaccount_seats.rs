//! Window-thread seat pool. A retired seat is neither released nor reassigned
//! while any of its tracked workers can still call per-seat hooks.
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use sunrise_hooks::{engine::release_seat, helper_workers::busy};

#[derive(Default)]
struct Pool {
    used: BTreeSet<usize>,
    retired: BTreeSet<usize>,
}
thread_local! {
    // All runtimes on the window thread share the same hook seat numbers.
    // Keep retired slots even when their originating runtime is dropped.
    static WINDOW_POOL: Rc<RefCell<Pool>> = Rc::default();
}
#[derive(Clone)]
pub(in crate::game) struct Seats(Rc<RefCell<Pool>>);
impl Default for Seats {
    fn default() -> Self {
        Self(WINDOW_POOL.with(Rc::clone))
    }
}
pub(in crate::game) struct Seat {
    pub(in crate::game) number: usize,
    pool: Seats,
}
impl Seats {
    pub(in crate::game) fn reap(&self) {
        // Never hold a pool borrow while dispatching hooks.
        let retired = std::mem::take(&mut self.0.borrow_mut().retired);
        for number in retired {
            if busy(number) {
                self.0.borrow_mut().retired.insert(number);
            } else {
                release_seat(number);
                self.0.borrow_mut().used.remove(&number);
            }
        }
    }
    pub(in crate::game) fn acquire(&self) -> Option<Seat> {
        self.reap();
        let number = (1..=16).find(|n| !self.0.borrow().used.contains(n) && !busy(*n))?;
        self.0.borrow_mut().used.insert(number);
        // Clear any idle hook state before assigning the slot.
        release_seat(number);
        Some(Seat {
            number,
            pool: self.clone(),
        })
    }
}
impl Drop for Seat {
    fn drop(&mut self) {
        self.pool.0.borrow_mut().retired.insert(self.number);
        self.pool.reap();
    }
}
