//! A short-lived snapshot of the connection currently owning the helper group.
//!
//! Its route is bound to a connection serial, not just an address: reconnecting to the
//! same server never makes an old route belong to the new connection.

use std::{cell::Cell, rc::Rc};

/// One shared binding for the running sessions in a group. Only the event-loop thread
/// can change it: the compare-and-set form prevents a stale action from replacing an owner.
#[derive(Clone, Default)]
pub(super) struct Lease(Rc<Cell<Option<u64>>>);

impl Lease {
    pub(super) fn owner(&self) -> Option<u64> {
        self.0.get()
    }

    pub(super) fn transition(&self, expected: Option<u64>, next: Option<u64>) -> bool {
        if self.owner() != expected {
            return false;
        }
        self.0.set(next);
        true
    }
}

/// A transfer may replace its transport, but an ordinary reconnect must get a new id.
pub(super) fn logical_serial(
    transport: Option<u64>,
    pending_transfer: bool,
    lineage: Option<u64>,
) -> Option<u64> {
    match transport {
        Some(serial) => Some(lineage.unwrap_or(serial)),
        None if pending_transfer => lineage,
        None => None,
    }
}

/// Reconfiguration and deferred transfer are not disconnects. Real errors and explicit
/// stops still end a helper; an initial connection may be waiting for world resources.
pub(super) fn session_alive(
    remote: bool,
    pending: bool,
    failed: bool,
    stopped: bool,
    ever_connected: bool,
) -> bool {
    !failed && !stopped && (remote || pending || !ever_connected)
}

/// Pack consent belongs to a server route, not to the whole account group.
pub(super) fn same_route(first: Option<&str>, second: Option<&str>) -> bool {
    first.is_some() && first == second
}

/// A user-entered address is never replaced by the leader's current route.
pub(super) fn selected_route(explicit: Option<&str>, leader: Option<&str>) -> Option<String> {
    explicit.or(leader).map(str::to_owned)
}

/// Decide whether a disconnected process host should yield its window to the selected
/// group owner. A failed handoff is not retried every frame, and a fatal host error or
/// splitscreen activation must continue through their own lifecycle paths instead.
#[derive(Clone, Copy)]
pub(super) struct Recovery {
    pub(super) designated_helper: bool,
    pub(super) host_connected: bool,
    pub(super) host_failed: bool,
    pub(super) helper_visible: bool,
    pub(super) switch_failed: bool,
    pub(super) split_active: bool,
}

impl Recovery {
    pub(super) fn should_show_owner(self) -> bool {
        self.designated_helper
            && !self.host_connected
            && !self.host_failed
            && !self.helper_visible
            && !self.switch_failed
            && !self.split_active
    }
}

pub(super) struct Route {
    pub(super) owner: u64,
    pub(super) address: String,
}

pub(super) struct Snapshot {
    pub(super) serial: u64,
    pub(super) route: Option<Route>,
    pub(super) pack_generation: u64,
    pub(super) reloading: bool,
    pub(super) pack_answer: Option<bool>,
}

impl Snapshot {
    pub(super) fn route(&self) -> Option<&str> {
        self.route
            .as_ref()
            .filter(|route| route.owner == self.serial)
            .map(|route| route.address.as_str())
    }

    /// Reject stale connections, route changes and any in-flight or incompatible pack reload.
    pub(super) fn can_transfer_to(
        &self,
        target: &Self,
        host_generation: u64,
        host_reloading: bool,
    ) -> bool {
        self.serial != target.serial
            && self.route().is_some()
            && self.route() == target.route()
            && self.compatible(target.pack_generation, target.reloading)
            && target.compatible(host_generation, host_reloading)
    }

    /// A helper's CPU data must come from the same resource generation as its leader.
    pub(super) fn compatible(&self, generation: u64, reloading: bool) -> bool {
        !reloading && !self.reloading && self.pack_generation == generation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> Snapshot {
        Snapshot {
            serial: 7,
            route: Some(Route {
                owner: 7,
                address: "server".into(),
            }),
            pack_generation: 11,
            reloading: false,
            pack_answer: Some(true),
        }
    }

    #[test]
    fn transfers_keep_identity_but_normal_disconnects_and_reconnects_do_not() {
        assert_eq!(logical_serial(Some(7), false, None), Some(7));
        assert_eq!(logical_serial(None, true, Some(7)), Some(7));
        assert_eq!(logical_serial(Some(8), false, Some(7)), Some(7));
        assert_eq!(logical_serial(None, false, Some(7)), None);
        assert_eq!(logical_serial(Some(9), false, None), Some(9));
        assert_eq!(logical_serial(None, true, None), None);
    }

    #[test]
    fn sessions_survive_reconfiguration_and_transfer_but_not_real_failures() {
        assert!(session_alive(true, false, false, false, true));
        assert!(session_alive(false, true, false, false, true));
        assert!(session_alive(false, false, false, false, false));
        assert!(!session_alive(false, false, false, false, true));
        assert!(!session_alive(true, false, true, false, true));
        assert!(!session_alive(true, false, false, true, true));
    }

    #[test]
    fn explicit_routes_and_pack_consent_are_separate() {
        assert_eq!(selected_route(Some("hub"), Some("backend")).as_deref(), Some("hub"));
        assert_eq!(selected_route(None, Some("backend")).as_deref(), Some("backend"));
        assert_eq!(selected_route(None, None), None);
        assert!(same_route(Some("hub"), Some("hub")));
        assert!(!same_route(Some("hub"), Some("backend")));
        assert!(!same_route(None, None));
    }

    #[test]
    fn running_members_share_one_owner_and_reject_stale_transitions() {
        let group = Lease::default();
        let first = group.clone();
        let second = group.clone();
        assert!(group.transition(None, Some(7)));
        assert_eq!(first.owner(), Some(7));
        assert_eq!(second.owner(), Some(7));
        assert!(group.transition(Some(7), Some(8)));
        assert_eq!(first.owner(), Some(8));
        assert_eq!(second.owner(), Some(8));
        assert!(!group.transition(Some(7), Some(9)));
        assert_eq!(first.owner(), Some(8));
        assert!(group.transition(Some(8), None));
        assert_eq!(second.owner(), None);
    }

    #[test]
    fn recovery_only_runs_once_for_a_disconnected_host_and_selected_helper() {
        let state = Recovery {
            designated_helper: true,
            host_connected: false,
            host_failed: false,
            helper_visible: false,
            switch_failed: false,
            split_active: false,
        };
        assert!(state.should_show_owner());
        assert!(
            !Recovery {
                designated_helper: false,
                ..state
            }
            .should_show_owner()
        );
        assert!(
            !Recovery {
                host_connected: true,
                ..state
            }
            .should_show_owner()
        );
        assert!(
            !Recovery {
                host_failed: true,
                ..state
            }
            .should_show_owner()
        );
        assert!(
            !Recovery {
                helper_visible: true,
                ..state
            }
            .should_show_owner()
        );
        assert!(
            !Recovery {
                switch_failed: true,
                ..state
            }
            .should_show_owner()
        );
        assert!(
            !Recovery {
                split_active: true,
                ..state
            }
            .should_show_owner()
        );
    }

    #[test]
    fn route_is_bound_to_the_exact_connection() {
        let mut leader = snapshot();
        assert_eq!(leader.route(), Some("server"));
        leader.serial = 8;
        assert_eq!(leader.route(), None);
        leader.route = None;
        assert_eq!(leader.route(), None);
    }

    #[test]
    fn transfer_requires_distinct_live_connections_on_a_matching_route_and_pack() {
        let old = snapshot();
        let mut target = snapshot();
        target.serial = 8;
        target.route.as_mut().unwrap().owner = 8;
        assert!(old.can_transfer_to(&target, 11, false));
        assert!(!old.can_transfer_to(&target, 12, false));
        assert!(!old.can_transfer_to(&target, 11, true));
        target.reloading = true;
        assert!(!old.can_transfer_to(&target, 11, false));
        target.reloading = false;
        target.pack_generation = 12;
        assert!(!old.can_transfer_to(&target, 11, false));
        target.pack_generation = 11;
        target.route.as_mut().unwrap().address = "different-server".into();
        assert!(!old.can_transfer_to(&target, 11, false));
        target.route = None;
        assert!(!old.can_transfer_to(&target, 11, false));
        let same = snapshot();
        assert!(!old.can_transfer_to(&same, 11, false));
    }

    #[test]
    fn resources_must_match_and_not_be_reloading() {
        let leader = snapshot();
        assert!(leader.compatible(11, false));
        assert!(!leader.compatible(12, false));
        assert!(!leader.compatible(11, true));
        let mut leader = leader;
        leader.reloading = true;
        assert!(!leader.compatible(11, false));
    }
}
