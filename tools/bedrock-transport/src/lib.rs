//! Experimental connected RakNet transport, not a Bedrock game client.
//!
//! Keep the endpoint alive for as long as the session exists; this wrapper owns
//! both. Send means local admission, not remote delivery. Call `stop` on normal
//! shutdown, and continuously consume incoming messages to prevent queue overflow.
//! The initial settings request and experimental batch codec are provided;
//! Login, encryption, and gameplay are absent.

pub mod batch;
pub mod settings;
pub mod session;

use std::{error::Error, net::SocketAddr};
use raknet_tokio::prelude::{
    Established, RakClient, RakPriority, RakReliability, RakSession, RakSessionError,
    RunningClient,
};

pub struct Transport {
    client: RakClient<RunningClient>,
    session: RakSession<Established>,
}

impl Transport {
    /// Opens a RakNet session to a numeric address. No Bedrock login occurs.
    pub async fn connect(peer: SocketAddr) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let client = RakClient::new(|_| {}).start().await?;
        match client.connect(peer).await {
            Ok(session) => Ok(Self { client, session }),
            Err(error) => {
                client.stop().await;
                Err(error.into())
            }
        }
    }

    /// Sends a complete message in reliable, ordered mode. The caller must
    /// use an application packet identifier; RakNet reserves several leading
    /// bytes for its own control packets. Bedrock batches start with 0xfe.
    pub async fn send(&mut self, bytes: Box<[u8]>) -> Result<(), RakSessionError> {
        self.session.send(bytes, RakReliability::ReliableOrdered, RakPriority::Normal).await
    }

    /// Receives a complete message; the caller must keep draining this queue.
    pub async fn recv(&mut self) -> Result<Box<[u8]>, RakSessionError> {
        self.session.recv::<Box<[u8]>>().await
    }

    /// Requests the initial settings using an uncompressed RakNet batch.
    /// On any error or cancellation the owner must stop and discard this
    /// session: a cancelled send may already have been admitted locally. A
    /// successful result does not install compression or perform Login.
    pub async fn request_settings(&mut self, protocol_version: i32) -> Result<settings::SettingsResponse, Box<dyn Error + Send + Sync>> {
        self.send(settings::request_network_settings(protocol_version)).await?;
        let bytes = self.recv().await?;
        Ok(settings::parse_settings_response(&bytes)?)
    }

    /// Ends this endpoint and its session. This does not guarantee remote delivery.
    pub async fn stop(self) {
        let Self { client, session } = self;
        drop(session);
        client.stop().await;
    }
}
