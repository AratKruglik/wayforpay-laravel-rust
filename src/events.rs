//! Port of `Events/WayForPayCallbackReceived.php`.

use laravel::event::Event;
use laravel::queue::Queueable;
use serde_json::Value;

/// Dispatched for every webhook whose signature checks out. `Queueable` lets queued listeners handle it, as PHP's
/// `SerializesModels` does. See ADR 0012.
#[derive(Clone, Debug, Event, Queueable)]
pub struct WayForPayCallbackReceived {
    pub data: Value,
}
