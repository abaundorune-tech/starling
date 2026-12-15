//! Preparation of a separately selected helper identity, never the active player.
//! An identity alone is not a running session. The caller must re-check its leader
//! and resource generation before creating a connection, and drop it when stale.
use std::sync::{
    Arc, mpsc,
    atomic::{AtomicBool, Ordering},
};

/// A token-bearing identity. Deliberately has no Debug implementation.
pub struct Identity {
    pub name: String,
    pub uuid: u128,
    pub auth: Option<Arc<crate::auth::AuthSession>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Busy,
    Cancelled,
    Invalid,
    Unavailable,
}

/// One pending authorization, cancelled when dropped. Network requests already
/// started cannot be cancelled, and keep the shared worker permit until they end.
pub struct Pending {
    cancelled: Arc<AtomicBool>,
    receiver: mpsc::Receiver<Result<Identity, Error>>,
    pub resource_generation: u64,
    pub leader_serial: u64,
}
impl Pending {
    pub fn poll(&self) -> Result<Option<Identity>, Error> {
        match self.receiver.try_recv() {
            Ok(Ok(identity)) => Ok(Some(identity)),
            Ok(Err(error)) => Err(error),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err(Error::Unavailable),
        }
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
struct Permit(Arc<AtomicBool>);
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// One manager owns one authorization slot, including a cancelled worker still in IO.
#[derive(Default)]
pub struct Authorizer {
    busy: Arc<AtomicBool>,
}
impl Authorizer {
    pub fn start(
        &self,
        key: String,
        leader_key: Option<&str>,
        create_offline: bool,
        leader_serial: u64,
        resource_generation: u64,
    ) -> Result<Pending, Error> {
        if key.is_empty() || key.len() > 256 || leader_serial == 0 || leader_key == Some(key.as_str()) {
            return Err(Error::Invalid);
        }
        self.busy.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Error::Busy)?;
        let permit = Permit(self.busy.clone());
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = cancelled.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::Builder::new().name("starling-helper-auth".into()).spawn(move || {
            let _permit = permit;
            let result = (|| {
                let is_cancelled = || worker_cancelled.load(Ordering::Acquire);
                if is_cancelled() { return Err(Error::Cancelled); }
                if create_offline {
                    let name = key.strip_prefix("offline:").ok_or(Error::Invalid)?;
                    crate::accounts::save_offline_helper(name, &is_cancelled)
                        .map_err(|_| Error::Unavailable)?;
                }
                let player = crate::accounts::profiles().players().into_iter()
                    .find(|player| player.key() == key).ok_or(Error::Unavailable)?;
                let identity = match player {
                    starling_account::Player::Offline(name) => {
                        if !starling_account::OFFLINE || !starling_account::valid_offline_name(&name) {
                            return Err(Error::Unavailable);
                        }
                        Identity { uuid: sunrise_protocol::crypto::offline_uuid(&name), name, auth: None }
                    }
                    starling_account::Player::Account(_) => {
                        let auth = crate::accounts::session_for_account(&key).map_err(|_| Error::Unavailable)?;
                        Identity { name: auth.name.clone(), uuid: auth.uuid, auth: Some(auth) }
                    }
                };
                if is_cancelled() { return Err(Error::Cancelled); }
                Ok(identity)
            })();
            let _ = sender.send(result);
        }).map_err(|_| Error::Unavailable)?;
        Ok(Pending { cancelled, receiver, resource_generation, leader_serial })
    }
}
