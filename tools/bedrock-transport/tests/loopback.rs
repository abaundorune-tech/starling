use std::{error::Error, net::{SocketAddr, UdpSocket}, time::Duration};
use raknet_tokio::prelude::{RakPriority, RakReliability, RakServer};
use starling_bedrock_transport_prototype::Transport;

// The server and client below are RakNet peers, not a Minecraft implementation.
#[tokio::test]
async fn connected_ordered_and_fragmented_messages() -> Result<(), Box<dyn Error + Send + Sync>> {
    tokio::time::timeout(Duration::from_secs(30), async {
        // The upstream server API does not expose its bound address. Reserve an
        // ephemeral port briefly; an unrelated process could still race this bind.
        let probe = UdpSocket::bind("127.0.0.1:0")?;
        let address: SocketAddr = probe.local_addr()?;
        drop(probe);
        let mut server = RakServer::new(address, |_| {}).start().await?;
        let server_task = tokio::spawn(async move {
            let result: Result<(), Box<dyn Error + Send + Sync>> = async {
                let mut session = server.accept().await?;
                for _ in 0..4 {
                    let packet = session.recv::<Box<[u8]>>().await?;
                    session.send(packet, RakReliability::ReliableOrdered, RakPriority::Normal).await?;
                }
                Ok(())
            }.await;
            // Keep the server alive until the client has received its echoes.
            // The client closes after receiving, so allow the session to end first.
            tokio::time::sleep(Duration::from_millis(500)).await;
            server.stop().await;
            result
        });
        let mut transport = Transport::connect(address).await?;
        let messages: Vec<Box<[u8]>> = vec![
            b"one".to_vec().into_boxed_slice(),
            (0..60_000).map(|i| (i % 251) as u8).collect::<Vec<_>>().into_boxed_slice(),
            b"three".to_vec().into_boxed_slice(),
            b"four".to_vec().into_boxed_slice(),
        ];
        for message in &messages {
            transport.send(message.clone()).await?;
        }
        for expected in &messages {
            assert_eq!(&transport.recv().await?, expected);
        }
        transport.stop().await;
        server_task.await??;
        Ok(())
    }).await.map_err(|_| "RakNet loopback timed out")?
}
