//! A short-lived snapshot of the connection currently owning the helper group.
//!
//! Its route is bound to a connection serial, not just an address: reconnecting to the
//! same server never makes an old route belong to the new connection.

use std::{cell::Cell, rc::Rc};

/// One shared binding for the running sessions in a group. Only the event-loop thread
/// can change it: the compare-and-set form prevents a stale action from replacing an owner.
#[derive(Clone, Default)]
pub(in crate::game) struct Lease(Rc<Cell<Option<u64>>>);

impl Lease {
    pub(in crate::game) fn owner(&self) -> Option<u64> {
        self.0.get()
    }

    pub(in crate::game) fn transition(&self, expected: Option<u64>, next: Option<u64>) -> bool {
        if self.owner() != expected {
            return false;
        }
        self.0.set(next);
        true
    }
}

/// A transfer may replace its transport, but an ordinary reconnect must get a new id.
pub(in crate::game) fn logical_serial(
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
pub(in crate::game) fn session_alive(
    remote: bool,
    pending: bool,
    failed: bool,
    stopped: bool,
    ever_connected: bool,
) -> bool {
    !failed && !stopped && (remote || pending || !ever_connected)
}

/// Pack consent belongs to a server route, not to the whole account group.
pub(in crate::game) fn same_route(first: Option<&str>, second: Option<&str>) -> bool {
    first.is_some() && first == second
}

/// A user-entered address is never replaced by the leader's current route.
pub(in crate::game) fn selected_route(explicit: Option<&str>, leader: Option<&str>) -> Option<String> {
    explicit.or(leader).map(str::to_owned)
}

/// Decide whether a disconnected process host should yield its window to the selected
/// group owner. A failed handoff is not retried every frame, and a fatal host error or
/// splitscreen activation must continue through their own lifecycle paths instead.
#[derive(Clone, Copy)]
pub(in crate::game) struct Recovery {
    pub(in crate::game) designated_helper: bool,
    pub(in crate::game) host_connected: bool,
    pub(in crate::game) host_failed: bool,
    pub(in crate::game) helper_visible: bool,
    pub(in crate::game) switch_failed: bool,
    pub(in crate::game) split_active: bool,
}

impl Recovery {
    pub(in crate::game) fn should_show_owner(self) -> bool {
        self.designated_helper
            && !self.host_connected
            && !self.host_failed
            && !self.helper_visible
            && !self.switch_failed
            && !self.split_active
    }
}

pub(in crate::game) struct Route {
    pub(in crate::game) owner: u64,
    pub(in crate::game) address: String,
}

pub(in crate::game) struct Snapshot {
    pub(in crate::game) serial: u64,
    pub(in crate::game) route: Option<Route>,
    pub(in crate::game) pack_generation: u64,
    pub(in crate::game) reloading: bool,
    pub(in crate::game) pack_answer: Option<bool>,
}

impl Snapshot {
    pub(in crate::game) fn route(&self) -> Option<&str> {
        self.route
            .as_ref()
            .filter(|route| route.owner == self.serial)
            .map(|route| route.address.as_str())
    }

    /// Reject stale connections, route changes and any in-flight or incompatible pack reload.
    pub(in crate::game) fn can_transfer_to(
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
    pub(in crate::game) fn compatible(&self, generation: u64, reloading: bool) -> bool {
        !reloading && !self.reloading && self.pack_generation == generation
    }
}

/// An explicit leadership transfer updates the manager's binding first. Any
/// other serial change (including same-address reconnect) retires the group.
pub(in crate::game) fn retired_group(
    bound: Option<u64>, observed: Option<u64>, same_resources: bool,
) -> bool {
    bound.is_some() && (!same_resources || bound != observed)
}
