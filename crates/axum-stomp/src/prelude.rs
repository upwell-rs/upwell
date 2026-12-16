//! STOMP pub/sub imports (`#[controller(ws = Stomp)]` + `#[topics]`, the typed [`Publisher`] and
//! [`Topic`]): `use upwell_axum_stomp::prelude::*;` (alongside `use upwell_axum::prelude::*;`).

#[cfg(not(target_family = "wasm"))]
pub use crate::{
    Publisher, Stomp, StompAuthenticated, StompConfig, StompConnect, StompPrincipal, StompSession,
    StompTopicBus,
};
#[cfg(not(target_family = "wasm"))]
pub use upwell_axum::{Topic, topics};
