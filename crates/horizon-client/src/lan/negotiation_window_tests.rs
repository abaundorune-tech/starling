/// The status ping is the honest part of the negotiation: a client of an older release inside
/// the window (26.2 down to 1.20.5) is told its own protocol, so its server list shows it
/// joinable; anything else — a release the adapter does not know, one below the window, the
/// pinned one — is told 26.3's, so its list shows it incompatible instead of half-joinable.
/// With `accept_older_clients` off, even 26.2 is told 26.3's.
///
/// Every path below is fully qualified: this file is `include!`d into `lan::conn::tests`, and
/// naming nothing from the surrounding imports keeps it independent of their shape.
#[test]
fn the_status_ping_reports_each_release_honestly() {
    let net = crate::lan::NetConfig {
        announce: false,
        listen: false,
        accept_older_clients: true,
        ..crate::lan::NetConfig::loopback(0, "Window - World".into(), 8)
    };
    let lan = crate::lan::Lan::start_with(
        std::sync::Arc::new(crate::lan::data::SyncData::empty()),
        net,
    )
    .unwrap();
    for protocol in [776, 775, 774, 773, 772, 771, 770, 769, 768, 767, 766] {
        assert_eq!(
            window_status_protocol(&lan, protocol),
            i64::from(protocol),
            "protocol {protocol}"
        );
    }
    for protocol in [765, 764, 763, 0, 999] {
        assert_eq!(
            window_status_protocol(&lan, protocol),
            i64::from(horizon_protocol::PROTOCOL_VERSION),
            "protocol {protocol} must be turned away, not translated"
        );
    }

    let net = crate::lan::NetConfig {
        announce: false,
        listen: false,
        ..crate::lan::NetConfig::loopback(0, "Window - World".into(), 8)
    };
    let lan = crate::lan::Lan::start_with(
        std::sync::Arc::new(crate::lan::data::SyncData::empty()),
        net,
    )
    .unwrap();
    assert_eq!(
        window_status_protocol(&lan, 776),
        i64::from(horizon_protocol::PROTOCOL_VERSION)
    );
}

/// One status ping over a local connection: the protocol the answer reports.
fn window_status_protocol(lan: &crate::lan::Lan, protocol: i32) -> i64 {
    let mut c = horizon_protocol::connection::Connection::local(lan.connect_local().unwrap());
    c.reader
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .unwrap();
    c.send(
        &horizon_protocol::packets::handshake::Serverbound::Intention(
            horizon_protocol::packets::handshake::Intention {
                protocol,
                host: "127.0.0.1".into(),
                port: 0,
                intent: horizon_protocol::packets::handshake::STATUS,
            },
        )
        .encode(),
    )
    .unwrap();
    c.send(
        &horizon_protocol::packets::status::Serverbound::StatusRequest(
            horizon_protocol::packets::Empty,
        )
        .encode(),
    )
    .unwrap();
    let (id, payload) = c.recv().unwrap();
    let horizon_protocol::packets::status::Clientbound::StatusResponse(p) =
        horizon_protocol::packets::status::Clientbound::decode(id, &payload).unwrap()
    else {
        panic!("expected the status response, got packet {id}");
    };
    let json: serde_json::Value = serde_json::from_str(&p.json).unwrap();
    json["version"]["protocol"].as_i64().unwrap()
}
