//! Local-only synthetic NetherNet peer test. No account tokens are used.
//!
//! Adapted from cinnabar-mc/nethernet's HTTP local-pair example.
//! Copyright 2026 Cinnabar contributors. Licensed under Apache-2.0; see
//! ../licenses/LICENSE and ../licenses/NOTICE. Changes: converted to an
//! isolated test, added bounded runtime, fragmentation and two-way checks.
//! API and loopback configuration described by cinnabar-mc/nethernet's
//! Apache-2.0 HTTP-signaling documentation at revision 22bd8877a1a75de41701c817309a25f9b0c707c6.
use bytes::Bytes;
use nethernet::session::IceConfig;
use nethernet_tokio::{
    ClientIceConfig, ConnectionConfig, HttpServerConfig, HttpSignaling,
    HttpSignalingServer, NetherClient, NetherServer, SelfSignedIdentity,
    ServerIceConfig, ServerIdentity,
};
use std::{error::Error, sync::Arc, time::{Duration, SystemTime}};

type TestResult = Result<(), Box<dyn Error>>;

#[tokio::test]
async fn loopback_signed_http_signaling_and_reliable_messages() -> TestResult {
    tokio::time::timeout(Duration::from_secs(90), async {
        let http = HttpSignalingServer::bind(
            "127.0.0.1:0".parse()?,
            HttpServerConfig { network_id: "local-server".into(), ..Default::default() },
        ).await?;
        let address = format!("http://{}", http.local_addr());
        let mut server = NetherServer::bind_with(http, ConnectionConfig {
            identity: Some(Arc::new(ServerIdentity::generate("local-test", SystemTime::now())?)),
            server_ice: Some(ServerIceConfig {
                ice: IceConfig::default(), bind_addr: "127.0.0.1:0".parse()?,
                turn_streams: Vec::new(), turn_tls: None,
            }),
            ..Default::default()
        }).await?;
        let mut client = NetherClient::connect_with(
            HttpSignaling::new("local-client".into())?, address,
            ConnectionConfig {
                identity: Some(Arc::new(SelfSignedIdentity::new(SystemTime::now(), Duration::from_secs(300))?)),
                client_ice: Some(ClientIceConfig {
                    ice: IceConfig::default(), bind_addr: Some("127.0.0.1:0".parse()?),
                    turn_streams: Vec::new(), turn_tls: None,
                }),
                ..Default::default()
            },
        ).await?;
        let mut peer = server.accept().await?;
        let long = vec![42u8; 300_000]; // exercises fragmentation
        client.send(Bytes::from_static(b"first")).await?;
        client.send(Bytes::copy_from_slice(&long)).await?;
        assert_eq!(&peer.reliable.recv().await?.ok_or("peer closed")?[..], b"first");
        assert_eq!(&peer.reliable.recv().await?.ok_or("peer closed")?[..], &long);
        peer.session.send(Bytes::from_static(b"ack")).await?;
        assert_eq!(&client.recv().await?.ok_or("client closed")?[..], b"ack");
        let mut retired = client.close();
        while retired.reliable.recv().await?.is_some() {}
        server.close().await?;
        Ok(())
    }).await.map_err(|_| "NetherNet loopback timed out")?
}
