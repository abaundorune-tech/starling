//! Resolve the group's designated connection without making the window owner its leader.
use super::*;

/// The initial helper shares these Arcs with the host. After independent reloads, equal
/// generation numbers alone do not prove that the contents are the same.
pub(super) fn same_pack(first: &Game<'_>, second: &Game<'_>) -> bool {
    pack_compat::same(
        &first.pack.render,
        &first.pack.source,
        &first.pack.data_source,
        &second.pack.render,
        &second.pack.source,
        &second.pack.data_source,
    )
}

impl Split<'_> {
    /// The original host owns the process and resources even when another account is the
    /// group leader. All group liveness, routes and pack answers come from the selected game.
    pub(super) fn group_leader_snapshot(&mut self, need_route: bool) -> Option<leader::Snapshot> {
        match self.host.multiaccount.leader_key.as_deref() {
            None => helper::Helper::leader_snapshot(&self.host, need_route),
            Some(key) => {
                let host = &self.host;
                self.helpers
                    .with_game(key, |game| {
                        let mut snapshot = helper::Helper::leader_snapshot(game, need_route)?;
                        // Keep liveness separate from readiness: a different resource store
                        // blocks preparation and promotion, but does not disconnect the group.
                        snapshot.reloading |= !same_pack(host, game);
                        Some(snapshot)
                    })
                    .flatten()
            }
        }
    }

    pub(super) fn group_leader_input(&mut self) -> Option<helper::LeaderInput> {
        match self.host.multiaccount.leader_key.as_deref() {
            None => helper::leader_input(&self.host),
            Some(key) => self.helpers.with_game(key, |game| helper::leader_input(game)).flatten(),
        }
    }

    pub(super) fn group_leader_serial(&mut self) -> Option<u64> {
        self.group_leader_snapshot(false)
            .map(|leader| leader.serial)
    }
}
