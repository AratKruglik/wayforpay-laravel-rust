//! Events dispatched by the package.

use laravel::event::Event;
use laravel::queue::Queueable;
use serde_json::Value;

/// Dispatched for every webhook whose signature checks out; queued listeners can handle it (ADR 0012).
#[derive(Clone, Debug, Event, Queueable)]
pub struct WayForPayCallbackReceived {
    /// The decoded webhook payload.
    pub data: Value,
}
