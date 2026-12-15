//! Transfer the group role without transferring the native window or reconnecting members.
use super::*;

impl Split<'_> {
    /// Commit only a live member on the same reusable route and resource generation. Commands
    /// and unfinished preparations from the old connection must not follow the new owner.
    pub(super) fn promote_leader(&mut self, expected: u64, key: Option<&str>) -> Result<u64> {
        if self.host.multiaccount.leader != Some(expected) {
            return Err("the group owner changed".into());
        }
        if self.host.multiaccount.leader_key.as_deref() == key {
            return Ok(expected);
        }
        let current = self
            .group_leader_snapshot(true)
            .ok_or("the leader is offline")?;
        if current.serial != expected {
            return Err("the group owner changed".into());
        }
        let target = match key {
            Some(key) => {
                let host = &self.host;
                self.helpers
                    .with_game(key, |game| {
                        let mut snapshot = helper::Helper::leader_snapshot(game, true)?;
                        snapshot.reloading |= !leader_selection::same_pack(host, game);
                        Some(snapshot)
                    })
                    .flatten()
            }
            None => helper::Helper::leader_snapshot(&self.host, true),
        }
        .ok_or("the selected account is offline")?;
        if !current.can_transfer_to(
            &target,
            self.host.pack.render.generation,
            self.host.pack_reload.is_some() || self.host.pending_pack_reload,
        ) {
            return Err("the selected account is not compatible with the group".into());
        }
        if !self
            .helpers
            .change_owner(Some(expected), Some(target.serial))
        {
            return Err("the group changed during the transfer".into());
        }
        self.host.multiaccount.leader_key = key.map(str::to_owned);
        self.host.multiaccount.leader = Some(target.serial);
        Ok(target.serial)
    }
}
