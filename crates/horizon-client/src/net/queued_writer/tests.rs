use super::*;
use horizon_protocol::connection::{Connection, Pipe};
use std::time::Duration;

#[test]
fn memory_payload_is_invisible_until_commit_and_keeps_large_body_exact() {
    let (a, b) = Pipe::pair();
    let (_, writer) = Connection::local(a).split();
    let writer = QueuedWriter::new(writer).unwrap();
    let mut peer = Connection::local(b);
    peer.reader
        .set_read_timeout(Some(Duration::from_millis(20)))
        .unwrap();
    let id = PayloadId("test:raw".into());
    let length = horizon_protocol::frame::MAX_UNCOMPRESSED + 1;
    let mut body = vec![42; length];
    body[0] = 7;
    let pending = writer.prepare_payload(body, &id).unwrap();
    assert!(peer.recv().is_err(), "uncommitted packet reached the pipe");
    assert!(
        writer
            .sender
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .stats()
            .reserved_bytes
            >= length
    );
    assert_eq!(
        writer
            .sender
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .stats()
            .queued_items,
        0
    );
    peer.reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    pending.publish().unwrap();
    let (packet, bytes) = peer.recv().unwrap();
    assert_eq!(packet, 7);
    assert_eq!(bytes.len(), length - 1);
    assert!(bytes.iter().all(|byte| *byte == 42));
}

#[test]
fn prepared_packets_are_intercepted_only_after_publication() {
    use horizon_protocol::connection::OutboundAction;
    let (a, b) = Pipe::pair();
    let (_, mut physical) = Connection::local(a).split();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let observed = seen.clone();
    physical.set_outbound_interceptor(Box::new(move |id, body| {
        observed.lock().unwrap().push((id, body.to_vec()));
        match id {
            1 => OutboundAction::Drop,
            2 => OutboundAction::Modify(vec![4, 44]),
            _ => OutboundAction::Send,
        }
    }));
    let queue = QueuedWriter::new(physical).unwrap();
    let mut peer = Connection::local(b);
    peer.reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let payload_id = PayloadId("test:raw".into());
    let abandoned = queue.prepare_payload(vec![9, 99], &payload_id).unwrap();
    drop(abandoned);
    for body in [vec![1, 11], vec![2, 22], vec![3, 33]] {
        queue
            .prepare_payload(body, &payload_id)
            .unwrap()
            .publish()
            .unwrap();
    }
    assert_eq!(peer.recv().unwrap(), (4, vec![44]));
    assert_eq!(peer.recv().unwrap(), (3, vec![33]));
    assert_eq!(
        *seen.lock().unwrap(),
        vec![(1, vec![1, 11]), (2, vec![2, 22]), (3, vec![3, 33])]
    );
    queue.shutdown();
}

#[test]
fn approved_packets_bypass_hook_and_stale_phase_is_rejected() {
    use horizon_protocol::connection::OutboundAction;
    let (a, b) = Pipe::pair();
    let (_, mut physical) = Connection::local(a).split();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let observed = seen.clone();
    physical.set_outbound_interceptor(Box::new(move |id, _| {
        observed.lock().unwrap().push(id);
        OutboundAction::Drop
    }));
    let queue = QueuedWriter::new(physical).unwrap();
    let mut peer = Connection::local(b);
    peer.reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    queue.send(&[1, 1]).unwrap();
    assert!(
        queue
            .release_approved(1, Phase::Configuration, vec![2], false)
            .is_err()
    );
    queue
        .release_approved(0, Phase::Configuration, vec![2, 22], false)
        .unwrap();
    queue
        .release_approved(0, Phase::Configuration, vec![3, 33], true)
        .unwrap();
    assert_eq!(peer.recv().unwrap(), (2, vec![22]));
    assert_eq!(peer.recv().unwrap(), (3, vec![33]));
    assert_eq!(*seen.lock().unwrap(), vec![1]);
    queue.shutdown();
}

#[test]
fn verification_queue_holds_one_packet_without_blocking_keepalive() {
    use super::super::verification_queue::{
        Disposition, Resolution, ResolveResult, VerificationQueue,
    };
    use horizon_protocol::{State, connection::OutboundAction, ids::play::serverbound as play};
    let (a, b) = Pipe::pair();
    let (_, mut physical) = Connection::local(a).split();
    let pending = Arc::new(Mutex::new(VerificationQueue::default()));
    let intercept = pending.clone();
    physical.set_outbound_interceptor(Box::new(move |id, body| {
        match intercept
            .lock()
            .unwrap()
            .inspect(1, State::Play, id, body, false, true, false, true)
        {
            Disposition::Pass => OutboundAction::Send,
            Disposition::Held(_) | Disposition::Refused => OutboundAction::Drop,
        }
    }));
    let queue = QueuedWriter::new(physical).unwrap();
    let mut peer = Connection::local(b);
    peer.reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    queue
        .transition_protocol(Phase::Play, &[play::KEEP_ALIVE as u8, 0])
        .unwrap();
    assert_eq!(peer.recv().unwrap(), (play::KEEP_ALIVE, vec![0]));
    queue.send(&[play::CHAT as u8, 42]).unwrap();
    queue.send(&[play::KEEP_ALIVE as u8, 7]).unwrap();
    assert_eq!(peer.recv().unwrap(), (play::KEEP_ALIVE, vec![7]));
    let ticket = pending.lock().unwrap().front().unwrap().ticket;
    let released = pending.lock().unwrap().resolve(ticket, Resolution::Send);
    let ResolveResult::Release {
        generation,
        body,
        prepared,
        ..
    } = released
    else {
        panic!("packet not released")
    };
    queue
        .release_approved(generation, Phase::Play, body, prepared)
        .unwrap();
    assert_eq!(peer.recv().unwrap(), (play::CHAT, vec![42]));
    assert_eq!(pending.lock().unwrap().pending_len(), 0);
    queue.shutdown();
}

#[test]
fn verified_worker_preserves_phase_and_prepared_packet_route() {
    use super::super::verification_queue::{Resolution, ResolveResult, VerificationControl};
    use horizon_protocol::{State, ids::play::serverbound as play};
    let (a, b) = Pipe::pair();
    let (_, physical) = Connection::local(a).split();
    let gate = Arc::new(VerificationControl::new(false, true));
    let queue = QueuedWriter::new_with_verification(physical, Some(gate.clone())).unwrap();
    let mut peer = Connection::local(b);
    peer.reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let ack = [horizon_protocol::ids::configuration::serverbound::FINISH_CONFIGURATION as u8];
    queue.transition_protocol(Phase::Play, &ack).unwrap();
    let ack_ticket = gate
        .wait_for_synchronous_ticket()
        .expect("transition prompt");
    gate.resolve_early(ack_ticket, &Resolution::Send)
        .unwrap()
        .unwrap();
    assert_eq!(peer.recv().unwrap(), (i32::from(ack[0]), vec![]));
    queue
        .prepare_payload(vec![play::CHAT as u8, 12], &PayloadId("test:raw".into()))
        .unwrap()
        .publish()
        .unwrap();
    queue.send(&[play::KEEP_ALIVE as u8, 13]).unwrap();
    assert_eq!(peer.recv().unwrap(), (play::KEEP_ALIVE, vec![13]));
    let waiting = gate.front().unwrap();
    assert_eq!(
        (waiting.generation, waiting.state, waiting.prepared),
        (1, State::Play, true)
    );
    queue
        .release_approved(
            waiting.generation,
            Phase::Play,
            waiting.body.clone(),
            waiting.prepared,
        )
        .unwrap();
    assert!(matches!(
        gate.queue
            .lock()
            .unwrap()
            .resolve(waiting.ticket, Resolution::Send),
        ResolveResult::Release { .. }
    ));
    assert_eq!(peer.recv().unwrap(), (play::CHAT, vec![12]));
    assert_eq!(gate.pending_len(), 0);
    assert_eq!(gate.history().len(), 3);
    queue.shutdown();
}

#[test]
fn verified_transition_waits_for_decision_and_reject_closes_connection() {
    use super::super::verification_queue::{Resolution, VerificationControl};
    use horizon_protocol::ids::configuration::serverbound as config;
    let (a, b) = Pipe::pair();
    let (_, physical) = Connection::local(a).split();
    let gate = Arc::new(VerificationControl::new(false, true));
    let queue = QueuedWriter::new_with_verification(physical, Some(gate.clone())).unwrap();
    let mut peer = Connection::local(b);
    peer.reader
        .set_read_timeout(Some(Duration::from_millis(30)))
        .unwrap();
    queue
        .transition_protocol(Phase::Play, &[config::FINISH_CONFIGURATION as u8])
        .unwrap();
    let ticket = gate
        .wait_for_synchronous_ticket()
        .expect("transition prompt");
    assert!(peer.recv().is_err(), "ACK was written before approval");
    gate.resolve_early(ticket, &Resolution::Reject)
        .unwrap()
        .unwrap();
    peer.reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    assert!(peer.recv().is_err(), "rejected ACK must never be sent");
    queue.shutdown();
}

#[test]
fn shutdown_wakes_writer_waiting_for_transition_decision() {
    use super::super::verification_queue::VerificationControl;
    use horizon_protocol::ids::configuration::serverbound as config;
    let (a, _b) = Pipe::pair();
    let (_, physical) = Connection::local(a).split();
    let gate = Arc::new(VerificationControl::new(false, false));
    let queue = QueuedWriter::new_with_verification(physical, Some(gate.clone())).unwrap();
    queue
        .transition_protocol(Phase::Play, &[config::FINISH_CONFIGURATION as u8])
        .unwrap();
    gate.wait_for_synchronous_ticket()
        .expect("transition prompt");
    queue.shutdown();
    let worker = queue.worker.lock().unwrap().take().unwrap();
    worker.join().expect("writer must stop after cancellation");
    assert_eq!(gate.pending_len(), 0);
}

#[test]
fn verified_worker_invalidates_old_packets_on_phase_transition() {
    use super::super::verification_queue::{Resolution, VerificationControl};
    use horizon_protocol::ids::{configuration::serverbound as config, play::serverbound as play};
    let (a, b) = Pipe::pair();
    let (_, physical) = Connection::local(a).split();
    let gate = Arc::new(VerificationControl::new(false, false));
    let queue = QueuedWriter::new_with_verification(physical, Some(gate.clone())).unwrap();
    let mut peer = Connection::local(b);
    peer.reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    queue
        .transition_protocol(Phase::Play, &[config::FINISH_CONFIGURATION as u8])
        .unwrap();
    let ack_ticket = gate
        .wait_for_synchronous_ticket()
        .expect("transition prompt");
    gate.resolve_early(ack_ticket, &Resolution::Send)
        .unwrap()
        .unwrap();
    peer.recv().unwrap();
    queue.send(&[play::CHAT as u8, 9]).unwrap();
    queue.send(&[play::KEEP_ALIVE as u8, 3]).unwrap();
    peer.recv().unwrap();
    let old = gate.front().unwrap();
    queue
        .transition_protocol(
            Phase::Configuration,
            &[play::CONFIGURATION_ACKNOWLEDGED as u8],
        )
        .unwrap();
    assert!(
        queue
            .release_approved(old.generation, Phase::Play, old.body, false)
            .is_err()
    );
    let ack_ticket = gate
        .wait_for_synchronous_ticket()
        .expect("transition prompt");
    gate.resolve_early(ack_ticket, &Resolution::Send)
        .unwrap()
        .unwrap();
    assert_eq!(peer.recv().unwrap().0, play::CONFIGURATION_ACKNOWLEDGED);
    queue.send(&[config::KEEP_ALIVE as u8, 4]).unwrap();
    assert_eq!(peer.recv().unwrap().0, config::KEEP_ALIVE);
    assert_eq!(gate.pending_len(), 0);
    queue.shutdown();
}

#[test]
fn abort_refunds_journal_and_buffer_space_and_shutdown_prevents_publication() {
    let (a, _b) = Pipe::pair();
    let (_, writer) = Connection::local(a).split();
    let writer = QueuedWriter::new(writer).unwrap();
    let id = PayloadId("test:raw".into());
    let pending = writer
        .prepare_payload(Vec::with_capacity(10000), &id)
        .unwrap();
    assert!(
        writer
            .sender
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .stats()
            .reserved_bytes
            >= 10000 + PUBLICATION_OVERHEAD
    );
    drop(pending);
    assert_eq!(
        writer
            .sender
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .stats()
            .reserved_bytes,
        0
    );
    let pending = writer.prepare_payload(vec![7], &id).unwrap();
    writer.shutdown();
    assert_eq!(pending.publish(), Err(PayloadSendError::Disconnected));
    assert!(writer.sender.lock().unwrap().is_none());
}

#[test]
fn handoff_drains_order_cancels_permits_and_stale_clones_do_not_close() {
    let (a, b) = Pipe::pair();
    let (_, physical) = Connection::local(a).split();
    let queue = QueuedWriter::new(physical).unwrap();
    let stale = queue.clone();
    let mut peer = Connection::local(b);
    peer.reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let unpublished = queue
        .prepare_payload(vec![9, 99], &PayloadId("test:pending".into()))
        .unwrap();
    queue.send(&[1, 11]).unwrap();
    queue
        .prepare_payload(vec![2, 22], &PayloadId("test:ready".into()))
        .unwrap()
        .publish()
        .unwrap();
    let mut physical = queue.drain_and_take().unwrap();
    assert_eq!(unpublished.publish(), Err(PayloadSendError::Disconnected));
    assert!(stale.send(&[8]).is_err());
    drop(stale);
    drop(queue);
    physical.send(&[3, 33]).unwrap();
    assert_eq!(peer.recv().unwrap(), (1, vec![11]));
    assert_eq!(peer.recv().unwrap(), (2, vec![22]));
    assert_eq!(peer.recv().unwrap(), (3, vec![33]));
}

#[test]
fn crossed_large_memory_writes_never_hold_the_receive_loop() {
    let (a, b) = Pipe::pair();
    let (mut read_a, write_a) = Connection::local(a).split();
    let (mut read_b, write_b) = Connection::local(b).split();
    read_a
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    read_b
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let a = QueuedWriter::new(write_a).unwrap();
    let b = QueuedWriter::new(write_b).unwrap();
    let length = 9 * 1024 * 1024;
    let mut body = vec![41; length];
    body[0] = 7;
    let id = PayloadId("test:large".into());
    a.prepare_payload(body.clone(), &id)
        .unwrap()
        .publish()
        .unwrap();
    b.prepare_payload(body, &id).unwrap().publish().unwrap();
    for read in [&mut read_a, &mut read_b] {
        let (id, bytes) = read.recv().unwrap();
        assert_eq!(id, 7);
        assert_eq!(bytes.len(), length - 1);
        assert!(bytes.iter().all(|b| *b == 41));
    }
    a.shutdown();
    b.shutdown();
}

#[test]
fn terminal_disconnect_drains_even_when_last_handle_drops() {
    let (a, b) = Pipe::pair();
    let (_, physical) = Connection::local(a).split();
    let queue = QueuedWriter::new(physical).unwrap();
    let mut peer = Connection::local(b);
    peer.reader
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    queue.send(&[1, 11]).unwrap();
    queue.disconnect(vec![2, 22]);
    assert!(queue.send(&[3]).is_err());
    drop(queue);
    assert_eq!(peer.recv().unwrap(), (1, vec![11]));
    assert_eq!(peer.recv().unwrap(), (2, vec![22]));
    assert!(peer.recv().is_err());
}
