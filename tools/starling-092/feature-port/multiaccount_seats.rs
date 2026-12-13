//! Window-thread seat pool. A retired seat is neither released nor reassigned
//! while any of its tracked workers can still call per-seat hooks.
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use sunrise_hooks::{engine::release_seat, helper_workers::busy};

#[derive(Default)]
struct Pool {
    used: BTreeSet<usize>,
    retired: BTreeSet<usize>,
}
#[derive(Default, Clone)]
pub(in crate::game) struct Seats(Rc<RefCell<Pool>>);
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
        // A new runtime can outlive an earlier pool's pending retirements.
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
