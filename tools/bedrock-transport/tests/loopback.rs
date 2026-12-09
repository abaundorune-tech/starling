use std::{error::Error, net::{SocketAddr, UdpSocket}, time::Duration};
use raknet_tokio::prelude::{RakPriority, RakReliability, RakServer};
use starling_bedrock_transport_prototype::Transport;

// The server and client below are RakNet peers, not a Minecraft implementation.
async fn echo(messages: Vec<Box<[u8]>>) -> Result<(), Box<dyn Error + Send + Sync>> {
    tokio::time::timeout(Duration::from_secs(30), async {
        // The upstream server API does not expose its bound address. Reserve an
        // ephemeral port briefly; an unrelated process could still race this bind.
        let probe = UdpSocket::bind("127.0.0.1:0")?;
        let address: SocketAddr = probe.local_addr()?;
        drop(probe);
        let mut server = RakServer::new(address, |_| {}).start().await?;
        let server_expected = messages.clone();
        let server_task = tokio::spawn(async move {
            let result: Result<(), Box<dyn Error + Send + Sync>> = async {
                let mut session = server.accept().await?;
                for (index, expected) in server_expected.iter().enumerate() {
                    let packet = session.recv::<Box<[u8]>>().await?;
                    if packet != *expected {
                        return Err(format!("server received message {index} out of order: got {} bytes, expected {}", packet.len(), expected.len()).into());
                    }
                    session.send(packet, RakReliability::ReliableOrdered, RakPriority::Normal).await?;
                }
                // Wait for a final application acknowledgement before dropping
                // the session: send() only queues messages locally.
                let done = session.recv::<Box<[u8]>>().await?;
                assert_eq!(&*done, b"done");
                Ok(())
            }.await;
            if let Err(error) = &result { eprintln!("{error}"); }
            server.stop().await;
            result
        });
        let mut transport = Transport::connect(address).await?;
        for message in &messages {
            transport.send(message.clone()).await?;
        }
        for (index, expected) in messages.iter().enumerate() {
            let actual = transport.recv().await?;
            assert!(actual == *expected, "message {index} mismatch: got len {}, first {:?}; expected len {}, first {:?}", actual.len(), actual.first(), expected.len(), expected.first());
        }
        transport.send(b"done".to_vec().into_boxed_slice()).await?;
        // Wait for the server to retire after reading our application ack.
        server_task.await??;
        transport.stop().await;
        Ok(())
    }).await.map_err(|_| "RakNet loopback timed out")?
}

#[tokio::test]
async fn connected_short_messages() -> Result<(), Box<dyn Error + Send + Sync>> {
    echo(vec![b"one".to_vec().into_boxed_slice(), b"two".to_vec().into_boxed_slice()]).await
}

#[tokio::test]
async fn connected_ordered_and_fragmented_messages() -> Result<(), Box<dyn Error + Send + Sync>> {
    echo(vec![
        b"one".to_vec().into_boxed_slice(),
        std::iter::once(0xfe).chain((0..59_999).map(|i| (i % 251) as u8)).collect::<Vec<_>>().into_boxed_slice(),
        b"three".to_vec().into_boxed_slice(),
        b"four".to_vec().into_boxed_slice(),
    ]).await
}
