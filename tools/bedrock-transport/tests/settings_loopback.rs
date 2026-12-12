use std::{error::Error, net::UdpSocket, time::Duration};
use raknet_tokio::prelude::{RakPriority, RakReliability, RakServer};
use starling_bedrock_transport_prototype::{Transport, batch::{self, Algorithm, Limits, Outgoing}, settings::{NetworkSettings, SettingsResponse}};

type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

// This is a synthetic peer and uses literal bytes, not a real Bedrock server.
#[tokio::test]
async fn request_and_receive_settings_over_raknet() -> TestResult {
    tokio::time::timeout(Duration::from_secs(30), async {
        let port = UdpSocket::bind("127.0.0.1:0")?;
        let address = port.local_addr()?;
        drop(port);
        let mut server = RakServer::new(address, |_| {}).start().await?;
        let task = tokio::spawn(async move {
            let result: TestResult = async {
                let mut session = server.accept().await?;
                let request = session.recv::<Box<[u8]>>().await?;
                assert_eq!(&*request, &[0xfe, 6, 0xc1, 1, 0, 0, 8, 0xb1]);
                let response: Box<[u8]> = Box::from([0xfe, 12, 0x8f, 1, 0, 2, 1, 0, 0, 5, 0, 0, 0, 0]);
                session.send(response, RakReliability::ReliableOrdered, RakPriority::Normal).await?;
                let compressed = session.recv::<Box<[u8]>>().await?;
                assert_eq!(batch::decode(&compressed, Limits::default())?, vec![vec![0x8f, 1]]);
                // Independent synthetic Snappy literal: decoded entry is [0x8f, 1].
                session.send(vec![0xfe, 1, 3, 8, 2, 0x8f, 1].into_boxed_slice(), RakReliability::ReliableOrdered, RakPriority::Normal).await?;
                // Wait for an application-level acknowledgement so the server
                // does not drop its session before its settings were received.
                assert_eq!(&*session.recv::<Box<[u8]>>().await?, b"done");
                Ok(())
            }.await;
            server.stop().await;
            result
        });
        let mut client = Transport::connect(address).await?;
        let response = client.request_settings(2225).await?;
        assert_eq!(response, SettingsResponse::Settings(NetworkSettings {
            compression_threshold: 512, compression_algorithm: 1, client_throttle_enabled: false,
            client_throttle_threshold: 5, client_throttle_scalar: 0.0,
        }));
        let framed = batch::encode(&[&[0x8f, 1]], Outgoing::Compressed { algorithm: Algorithm::Snappy, threshold: 1 }, Limits::default())?;
        client.send(framed.into_boxed_slice()).await?;
        let reply = client.recv().await?;
        assert_eq!(batch::decode(&reply, Limits::default())?, vec![vec![0x8f, 1]]);
        client.send(Box::from(*b"done")).await?;
        task.await??;
        client.stop().await;
        Ok(())
    }).await.map_err(|_| "settings test timed out")?
}
