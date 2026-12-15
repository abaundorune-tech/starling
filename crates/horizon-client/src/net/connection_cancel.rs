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
        peer.reader
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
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
        peer.reader
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        cancel.install(&client).unwrap();
        cancel.cancel();
        cancel.cancel();
        assert!(peer.recv().is_err());
    }

    #[test]
    fn concurrent_cancel_and_socket_publication_always_close_the_socket() {
        use std::sync::{Arc, Barrier};
        for _ in 0..64 {
            let cancel = Arc::new(ConnectionCancel::default());
            let barrier = Arc::new(Barrier::new(2));
            let (client, server) = Pipe::pair();
            let mut peer = Connection::local(server);
            peer.reader
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            let worker_cancel = cancel.clone();
            let worker_barrier = barrier.clone();
            let worker = std::thread::spawn(move || {
                let mut connection = Connection::local(client);
                worker_barrier.wait();
                let _ = worker_cancel.install(&connection);
                connection.writer.write_raw(&[42]).ok();
                connection
            });
            barrier.wait();
            cancel.cancel();
            let mut connection = worker.join().unwrap();
            assert!(connection.writer.write_raw(&[42]).is_err());
            // A byte may have been written before cancellation, but it is not a full frame.
            assert!(peer.recv().is_err());
        }
    }
}
