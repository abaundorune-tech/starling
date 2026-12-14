//! Compiled by test-workers.sh alongside the actual hooks and gameplay modules.
mod multiaccount_leader;
mod multiaccount_mirror;
mod multiaccount_movement;
mod multiaccount_pack_compat;
mod multiaccount_preparation;
mod multiaccount_seats;
use crate::helper_workers::{self as workers, Kind, Writer};
use multiaccount_seats::Seats;
use std::{
    sync::{Arc, mpsc::channel},
    thread::{self, Builder},
    time::{Duration, Instant},
};

fn wait_until(mut predicate: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !predicate() {
        assert!(Instant::now() < end, "worker did not drain");
        thread::sleep(Duration::from_millis(1));
    }
}
fn block(seat: usize, kind: Kind) -> std::sync::mpsc::Sender<()> {
    let (tx, rx) = channel();
    let (started, observed) = channel();
    assert!(
        workers::spawn(seat, kind, Builder::new(), move || {
            started.send(crate::seat()).unwrap();
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
        })
        .unwrap()
        .is_none()
    );
    assert_eq!(observed.recv_timeout(Duration::from_secs(5)).unwrap(), seat);
    tx
}
#[test]
fn reader_cannot_reset_or_reuse_a_live_seat() {
    let pool = Seats::default();
    let seat = pool.acquire().unwrap();
    let n = seat.number;
    let tx = block(n, Kind::Reader);
    crate::engine::set_seat(n);
    crate::look::update(|look| look.camera_name_tag = true);
    crate::engine::set_seat(0);
    drop(seat);
    pool.reap();
    assert!(crate::look::engine::get(n).camera_name_tag);
    assert!(!crate::look::engine::get(0).camera_name_tag);
    let other = pool.acquire().unwrap();
    assert_ne!(n, other.number);
    tx.send(()).unwrap();
    wait_until(|| !workers::draining());
    pool.reap();
    assert!(!crate::look::engine::get(n).camera_name_tag);
    assert_eq!(pool.acquire().unwrap().number, n);
    assert_eq!(crate::seat(), 0);
}
#[test]
fn separate_runtimes_cannot_share_a_live_slot() {
    let first = Seats::default();
    let seat = first.acquire().unwrap();
    let second = Seats::default();
    assert_ne!(second.acquire().unwrap().number, seat.number);
}

#[test]
fn an_old_runtime_cannot_clear_a_slot_reused_by_its_replacement() {
    let old = Seats::default();
    let seat = old.acquire().unwrap();
    let n = seat.number;
    let worker = block(n, Kind::Reader);
    drop(seat);

    let replacement = Seats::default();
    let other = replacement.acquire().unwrap();
    assert_ne!(other.number, n);
    worker.send(()).unwrap();
    wait_until(|| !workers::draining());

    let reused = replacement.acquire().unwrap();
    assert_eq!(reused.number, n);
    crate::engine::set_seat(n);
    crate::look::update(|look| look.camera_name_tag = true);
    crate::engine::set_seat(0);
    old.reap();
    assert!(crate::look::engine::get(n).camera_name_tag);
}
#[test]
fn writer_outlives_reader_and_dropped_queue_owner() {
    let (tx, rx) = channel();
    let (started, ready) = channel();
    workers::spawn(4, Kind::Reader, Builder::new(), move || {
        let worker = thread::spawn(move || rx.recv_timeout(Duration::from_secs(5)).unwrap());
        drop(Writer::new(crate::seat(), worker));
        started.send(()).unwrap();
    })
    .unwrap();
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(workers::busy(4));
    assert!(!workers::busy(0));
    tx.send(()).unwrap();
    wait_until(|| !workers::draining());
}
#[test]
fn writer_alone_blocks_reload_and_seat_reuse() {
    let pool = Seats::default();
    let seat = pool.acquire().unwrap();
    let n = seat.number;
    let (tx, rx) = channel();
    drop(Writer::new(
        n,
        thread::spawn(move || rx.recv_timeout(Duration::from_secs(5)).unwrap()),
    ));
    drop(seat);
    assert!(workers::draining());
    assert!(workers::busy(n));
    assert_ne!(pool.acquire().unwrap().number, n);
    tx.send(()).unwrap();
    wait_until(|| !workers::draining());
    assert_eq!(pool.acquire().unwrap().number, n);
}
#[test]
fn concurrent_join_keeps_poll_nonblocking_and_returns_transport_once() {
    let (tx, rx) = channel();
    let writer = Arc::new(Writer::new(
        3,
        thread::spawn(move || {
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
            17
        }),
    ));
    let other = writer.clone();
    let joining = thread::spawn(move || other.join().unwrap().unwrap());
    for _ in 0..100 {
        assert!(workers::busy(3));
        thread::yield_now();
    }
    tx.send(()).unwrap();
    assert_eq!(joining.join().unwrap(), 17);
    assert!(writer.join().is_none());
    assert!(!workers::busy(3));
}
#[test]
fn transfer_waits_for_both_connections() {
    let first = block(6, Kind::Reader);
    let next = block(6, Kind::Reader);
    next.send(()).unwrap();
    assert!(workers::busy(6));
    assert!(!workers::busy(7));
    first.send(()).unwrap();
    wait_until(|| !workers::draining());
}
#[test]
fn resource_loaders_are_serialized_even_across_pool_recreation() {
    let loader = block(1, Kind::Resources);
    let pool = Seats::default();
    assert_eq!(pool.acquire().unwrap().number, 2);
    assert_eq!(
        workers::spawn(2, Kind::Resources, Builder::new(), || {})
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::WouldBlock
    );
    loader.send(()).unwrap();
    wait_until(|| !workers::draining());
    let second = block(2, Kind::Resources);
    second.send(()).unwrap();
    wait_until(|| !workers::draining());
}
#[test]
fn host_keeps_its_handles_and_is_not_tracked() {
    let reader = workers::spawn(0, Kind::Reader, Builder::new(), || {})
        .unwrap()
        .unwrap();
    let writer = Writer::new(0, thread::spawn(|| 42));
    assert!(!workers::draining());
    reader.join().unwrap();
    assert_eq!(writer.join().unwrap().unwrap(), 42);
}
#[test]
fn panic_does_not_strand_a_seat() {
    let tx = block(8, Kind::Reader);
    let writer = Writer::new(8, thread::spawn(|| panic!("expected test panic")));
    assert!(writer.join().unwrap().is_err());
    assert!(workers::busy(8));
    tx.send(()).unwrap();
    wait_until(|| !workers::draining());
}
#[test]
fn sixteen_unique_slots_and_recovery() {
    let pool = Seats::default();
    let seats: Vec<_> = (1..=16)
        .map(|n| {
            let s = pool.acquire().unwrap();
            assert_eq!(s.number, n);
            s
        })
        .collect();
    assert!(pool.acquire().is_none());
    drop(seats);
    assert_eq!(pool.acquire().unwrap().number, 1);
}
#[test]
fn handoff_rejects_old_routes_and_reloads() {
    use multiaccount_leader::{Route, Snapshot};
    let make = |serial| Snapshot {
        serial,
        route: Some(Route {
            owner: serial,
            address: "local".into(),
        }),
        pack_generation: 7,
        reloading: false,
        pack_answer: None,
    };
    let a = make(1);
    let mut b = make(2);
    assert!(a.can_transfer_to(&b, 7, false));
    assert!(!a.can_transfer_to(&b, 7, true));
    assert!(!a.can_transfer_to(&b, 8, false));
    b.route.as_mut().unwrap().owner = 1;
    assert!(!a.can_transfer_to(&b, 7, false));
}
#[test]
fn equal_generation_numbers_do_not_imply_shared_render_resources() {
    let render = Arc::new(1);
    assert!(!multiaccount_pack_compat::same(
        &render,
        &2,
        &3,
        &Arc::new(1),
        &2,
        &3
    ));
    assert!(multiaccount_pack_compat::same(
        &render, &2, &3, &render, &2, &3
    ));
}
#[test]
fn cancelling_preparation_reaches_its_worker() {
    let prep = multiaccount_preparation::Preparation::new(5);
    assert!(!prep.compatible(5, true));
    assert!(!prep.compatible(6, false));
    let cancel = prep.cancellation();
    drop(prep);
    assert!(cancel.load(std::sync::atomic::Ordering::Acquire));
}
#[test]
fn stale_or_inactive_input_is_discarded() {
    use multiaccount_mirror::*;
    let m = from_input(1, 90., None, true);
    assert!(m.forward);
    assert_eq!(gated(m, false), Movement::default());
    assert!(!same_sessions((3, 4), 5, Some((3, 6)), Some(5), false));
    assert!(!same_sessions((3, 4), 5, Some((3, 4)), Some(5), true));
    assert_eq!(from_input(1, f32::NAN, None, true), Movement::default());
}

mod multiaccount_shared;
#[test]
fn reconnect_requires_window_recovery_before_manager_cleanup() {
    use multiaccount_leader::retired_group;
    assert!(retired_group(Some(8), Some(9), true));
    assert!(retired_group(Some(8), None, true));
    assert!(retired_group(Some(8), Some(8), false));
    assert!(!retired_group(None, Some(9), true));
    assert!(!retired_group(Some(9), Some(9), true));
}
#[test]
fn window_event_unwind_restores_dashboard_ownership() {
    let mut owner = 1;
    let mut guest = 2;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        multiaccount_shared::with_shared(
            &mut owner,
            &mut guest,
            |v| v,
            |v| {
                *v = 3;
                panic!("simulated event unwind");
            },
        );
    }));
    assert!(result.is_err());
    assert_eq!((owner, guest), (3, 2));
}
#[test]
fn completed_writer_can_still_be_taken_after_reaping() {
    let writer = Writer::new(5, thread::spawn(|| 99));
    wait_until(|| !workers::draining());
    assert_eq!(writer.join().unwrap().unwrap(), 99);
    assert!(writer.join().is_none());
}
#[test]
fn resource_guard_is_not_held_by_an_idle_network_reader() {
    let tx = block(3, Kind::Reader);
    assert!(!workers::loading());
    let loader = block(4, Kind::Resources);
    assert!(workers::loading());
    loader.send(()).unwrap();
    wait_until(|| !workers::loading());
    assert!(workers::draining());
    tx.send(()).unwrap();
    wait_until(|| !workers::draining());
}
#[test]
fn mirror_only_targets_the_bound_hidden_connection() {
    use multiaccount_mirror::same_sessions;
    let bound = (2, 3);
    assert!(same_sessions(bound, 4, Some(bound), Some(4), false));
    assert!(!same_sessions(bound, 4, Some(bound), Some(5), false));
    assert!(!same_sessions(bound, 4, Some(bound), None, false));
    assert!(!same_sessions(bound, 4, None, Some(4), false));
    assert!(!same_sessions(bound, 4, Some((1, 3)), Some(4), false));
}
