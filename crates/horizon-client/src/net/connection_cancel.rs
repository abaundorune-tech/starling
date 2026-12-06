//! Cancellation across connection setup and play, including before a writer exists.
use horizon_protocol::connection::{Closer, Connection};
use std::sync::Mutex;

#[derive(Default)]
struct State {
    cancelled: bool,
    closer: Option<Closer>,
}

/// Serializes cancellation with publishing the socket: cancellation before a slow connect
/// completes must prevent that connection from logging in later.
#[derive(Default)]
pub(super) struct ConnectionCancel(Mutex<State>);

impl ConnectionCancel {
    pub(super) fn install(&self, connection: &Connection) -> Result<(), String> {
        let closer = connection.writer.closer().map_err(|e| e.to_string())?;
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if state.cancelled {
            drop(state);
            closer.close();
            return Err("connection cancelled".into());
        }
        state.closer = Some(closer);
        Ok(())
    }

    pub(super) fn cancel(&self) {
        let closer = {
            let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
            state.cancelled = true;
            state.closer.take()
        };
        if let Some(closer) = closer {
            closer.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_protocol::connection::Pipe;

    #[test]
    fn cancellation_before_socket_publication_closes_the_late_socket() {
        let cancel = ConnectionCancel::default();
        cancel.cancel();
        let (client, server) = Pipe::pair();
        let mut client = Connection::local(client);
        let mut peer = Connection::local(server);
        assert!(cancel.install(&client).is_err());
        assert!(client.writer.write_raw(&[1]).is_err());
        assert!(peer.recv().is_err());
    }

    #[test]
    fn cancellation_after_publication_closes_the_socket_and_is_idempotent() {
        let cancel = ConnectionCancel::default();
        let (client, server) = Pipe::pair();
        let client = Connection::local(client);
        let mut peer = Connection::local(server);
        cancel.install(&client).unwrap();
        cancel.cancel();
        cancel.cancel();
        assert!(peer.recv().is_err());
    }
}
