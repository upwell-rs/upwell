//! Common imports for a JSON-envelope WebSocket app: `use upwell_axum_json_ws::prelude::*;`
//! (alongside `use upwell_axum::prelude::*;`).

#[cfg(not(target_family = "wasm"))]
pub use crate::JsonWs;
