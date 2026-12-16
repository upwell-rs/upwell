//! Deterministic allocation contracts for the per-call scopes of HTTP requests and WebSocket
//! messages.
//!
//! What a call allocates must follow what its entry plans, never the number of components
//! registered in its scope, and an HTTP route that injects nothing must allocate no more than
//! the same route on raw axum. Every call runs on the test thread, to which allocation tracking
//! is scoped.

#[path = "../../../di/src/test_support/alloc.rs"]
mod alloc;
mod http;
#[path = "../../../di/src/test_support/roster.rs"]
mod roster;
#[cfg(feature = "ws")]
mod ws;

#[cfg(feature = "ws")]
use std::sync::Arc;

#[cfg(feature = "ws")]
use upwell_di::Component;

/// A singleton an entry injects, which a call reads without opening its scope.
#[cfg(feature = "ws")]
struct Clock;

#[cfg(feature = "ws")]
impl Component for Clock {
    type Handle = Arc<Self>;

    const ID: &'static str = "contract-clock";
    const NAME: &'static str = "Clock";

    fn into_handle(self) -> Arc<Self> {
        Arc::new(self)
    }
}
