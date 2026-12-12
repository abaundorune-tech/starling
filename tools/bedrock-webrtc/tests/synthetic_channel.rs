//! Synthetic in-memory ICE/DTLS/SCTP smoke test. No real socket or signaling.
use std::{collections::VecDeque, error::Error, net::SocketAddr, time::{Duration, Instant}};
use str0m::{Candidate, Event, Input, Output, Rtc};
use str0m::net::{Protocol, Receive};

struct Packet {
    protocol: Protocol,
    source: SocketAddr,
    destination: SocketAddr,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct Seen {
    opened: bool,
    received: bool,
}

// str0m requires a complete output drain after each mutation. Queue datagrams
// for later delivery, never re-enter either engine from inside the drain.
fn drain(rtc: &mut Rtc, queue: &mut VecDeque<Packet>, seen: &mut Seen) -> Result<(), Box<dyn Error>> {
    loop {
        match rtc.poll_output()? {
            Output::Timeout(_) => return Ok(()),
            Output::Transmit(packet) => {
                assert!(queue.len() < 10_000, "unexpected output flood");
                queue.push_back(Packet { protocol: packet.proto, source: packet.source,
                    destination: packet.destination, bytes: packet.contents.to_vec() });
            }
            Output::Event(Event::ChannelOpen(_, label)) if label == "synthetic" => seen.opened = true,
            Output::Event(Event::ChannelData(data)) if data.binary && data.data == b"synthetic payload" => seen.received = true,
            Output::Event(_) => {}
        }
    }
}

#[test]
fn two_peers_exchange_a_binary_message() -> Result<(), Box<dyn Error>> {
    str0m::crypto::from_feature_flags().install_process_default();
    let mut now = Instant::now();
    let a_addr: SocketAddr = "127.0.0.1:31001".parse()?;
    let b_addr: SocketAddr = "127.0.0.1:31002".parse()?;
    let mut a = Rtc::new(now);
    let mut b = Rtc::new(now);
    let mut queue = VecDeque::new();
    let mut a_seen = Seen::default();
    let mut b_seen = Seen::default();
    drain(&mut a, &mut queue, &mut a_seen)?;
    drain(&mut b, &mut queue, &mut b_seen)?;
    a.add_local_candidate(Candidate::host(a_addr, "udp")?);
    drain(&mut a, &mut queue, &mut a_seen)?;
    b.add_local_candidate(Candidate::host(b_addr, "udp")?);
    drain(&mut b, &mut queue, &mut b_seen)?;

    let mut change = a.sdp_api();
    let channel = change.add_channel("synthetic".into());
    let (offer, pending) = change.apply().expect("offer");
    drain(&mut a, &mut queue, &mut a_seen)?;
    let answer = b.sdp_api().accept_offer(offer)?;
    drain(&mut b, &mut queue, &mut b_seen)?;
    a.sdp_api().accept_answer(pending, answer)?;
    drain(&mut a, &mut queue, &mut a_seen)?;

    let mut sent = false;
    for _ in 0..3000 {
        while let Some(packet) = queue.pop_front() {
            let (rtc, seen) = if packet.destination == a_addr { (&mut a, &mut a_seen) }
                else if packet.destination == b_addr { (&mut b, &mut b_seen) }
                else { panic!("unexpected packet destination") };
            rtc.handle_input(Input::Receive(now, Receive { proto: packet.protocol,
                source: packet.source, destination: packet.destination,
                contents: packet.bytes.as_slice().try_into()? }))?;
            drain(rtc, &mut queue, seen)?;
        }
        if a_seen.opened && !sent {
            let mut writer = a.channel(channel).expect("open channel");
            assert!(writer.write(true, b"synthetic payload")?);
            sent = true;
            drain(&mut a, &mut queue, &mut a_seen)?;
        }
        if b_seen.received { assert!(b_seen.opened); return Ok(()); }
        now += Duration::from_millis(10);
        a.handle_input(Input::Timeout(now))?;
        drain(&mut a, &mut queue, &mut a_seen)?;
        b.handle_input(Input::Timeout(now))?;
        drain(&mut b, &mut queue, &mut b_seen)?;
    }
    panic!("synthetic connection timed out: opened={}, sent={sent}", a_seen.opened)
}
