use std::{error::Error, net::UdpSocket, time::Duration};
use raknet_tokio::prelude::{RakPriority, RakReliability, RakServer};
use starling_bedrock_transport_prototype::{batch::{self, Limits}, session::{AwaitSettings, SessionError}, Transport};

type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

// A synthetic peer; it performs no Bedrock Login or server authentication.
#[tokio::test]
async fn negotiates_and_switches_to_snappy() -> TestResult {
    tokio::time::timeout(Duration::from_secs(30), async {
        let port = UdpSocket::bind("127.0.0.1:0")?;
        let address = port.local_addr()?;
        drop(port);
        let mut server = RakServer::new(address, |_| {}).start().await?;
        let task = tokio::spawn(async move {
            let result: TestResult = async {
                let mut peer = server.accept().await?;
                let request = peer.recv::<Box<[u8]>>().await?;
                assert_eq!(&*request, &[0xfe, 6, 0xc1, 1, 0, 0, 8, 0xb1]);
                let reply = vec![0xfe, 12, 0x8f, 1, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0].into_boxed_slice();
                peer.send(reply, RakReliability::ReliableOrdered, RakPriority::Normal).await?;
                let batch = peer.recv::<Box<[u8]>>().await?;
                assert_eq!(batch[1], 1); // Snappy, selected by settings.
                assert_eq!(batch::decode(&batch, Limits::default())?, vec![vec![0x8f, 1]]);
                // Synthetic multi-packet response with an uncompressed tag.
                let response = vec![0xfe, 0xff, 2, 0x8f, 1, 1, 2].into_boxed_slice();
                peer.send(response, RakReliability::ReliableOrdered, RakPriority::Normal).await?;
                let ack = peer.recv::<Box<[u8]>>().await?;
                assert_eq!(batch::decode(&ack, Limits::default())?, vec![b"done".to_vec()]);
                Ok(())
            }.await;
            server.stop().await;
            result
        });
        let transport = Transport::connect(address).await?;
        let mut session = AwaitSettings::new(transport).negotiate_2225(Duration::from_secs(5), Limits::default()).await?;
        assert_eq!(session.settings().compression_algorithm, 1);
        session.send_packets(&[&[0x8f, 1]]).await?;
        assert_eq!(session.receive_packets().await?, vec![vec![0x8f, 1], vec![2]]);
        // The acknowledgment is also sent through the negotiated batch codec.
        session.send_packets(&[b"done"]).await?;
        task.await??;
        session.stop().await;
        Ok(())
    }).await.map_err(|_| "session test timed out")?
}

#[tokio::test]
async fn cancelled_receive_poisons_connection() -> TestResult {
    tokio::time::timeout(Duration::from_secs(30), async {
        let port = UdpSocket::bind("127.0.0.1:0")?;
        let address = port.local_addr()?;
        drop(port);
        let mut server = RakServer::new(address, |_| {}).start().await?;
        let task = tokio::spawn(async move {
            let result: TestResult = async {
                let mut peer = server.accept().await?;
                let _ = peer.recv::<Box<[u8]>>().await?;
                let reply = vec![0xfe, 12, 0x8f, 1, 0, 0, 0xff, 0xff, 0, 0, 0, 0, 0, 0].into_boxed_slice();
                peer.send(reply, RakReliability::ReliableOrdered, RakPriority::Normal).await?;
                // Keep the peer open long enough for a receive timeout.
                tokio::time::sleep(Duration::from_millis(250)).await;
                Ok(())
            }.await;
            server.stop().await;
            result
        });
        let transport = Transport::connect(address).await?;
        let mut session = AwaitSettings::new(transport).negotiate_2225(Duration::from_secs(5), Limits::default()).await?;
        assert!(tokio::time::timeout(Duration::from_millis(50), session.receive_packets()).await.is_err());
        assert_eq!(session.send_packets(&[b"test"]).await, Err(SessionError::Poisoned));
        session.stop().await;
        task.await??;
        Ok(())
    }).await.map_err(|_| "cancellation test timed out")?
}

#[tokio::test]
async fn rejects_unknown_compression_and_login_status() -> TestResult {
    tokio::time::timeout(Duration::from_secs(30), async {
        for (response, expected) in [
            (vec![0xfe, 12, 0x8f, 1, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0], 2),
            (vec![0xfe, 5, 2, 0, 0, 0, 1], 1),
        ] {
            let port = UdpSocket::bind("127.0.0.1:0")?;
            let address = port.local_addr()?;
            drop(port);
            let mut server = RakServer::new(address, |_| {}).start().await?;
            let task = tokio::spawn(async move {
                let mut peer = server.accept().await?;
                let _ = peer.recv::<Box<[u8]>>().await?;
                peer.send(response.into_boxed_slice(), RakReliability::ReliableOrdered, RakPriority::Normal).await?;
                tokio::time::sleep(Duration::from_millis(200)).await;
                server.stop().await;
                Ok::<(), Box<dyn Error + Send + Sync>>(())
            });
            let transport = Transport::connect(address).await?;
            let result = AwaitSettings::new(transport).negotiate_2225(Duration::from_secs(5), Limits::default()).await;
            if expected == 2 {
                assert!(matches!(result, Err(SessionError::UnsupportedCompression(2))));
            } else {
                assert!(matches!(result, Err(SessionError::Rejected(1))));
            }
            task.await??;
        }
        Ok(())
    }).await.map_err(|_| "rejection test timed out")?
}
