//! Common imports for building an HTTP controller app: `use upwell_axum::prelude::*;` (pair with
//! the `upwell` crate's `use upwell::prelude::*;` for the core framework and `app!`).
//!
//! The controller and route macros are available on every target; the server extractors,
//! `Router`, `App` and DI types are the server surface, compiled out on a wasm client build
//! (where the generated `{Controller}Client` is used directly rather than the prelude).

pub use crate::{controller, delete, dto, get, handlers, head, options, patch, post, put, route};

#[cfg(not(target_family = "wasm"))]
pub use crate::axum::extract::{Extension, Json, Path, Query, State};
#[cfg(not(target_family = "wasm"))]
pub use crate::axum::response::IntoResponse;
#[cfg(not(target_family = "wasm"))]
pub use crate::axum::{Router, http};
#[cfg(not(target_family = "wasm"))]
pub use crate::scope::HttpRequest;
#[cfg(not(target_family = "wasm"))]
pub use crate::{App, Axum, AxumAppBuilder, AxumAppServe, AxumConfig, Controller, Inject};

/// WebSocket controller imports (`#[controller(ws = ..)]` + `#[message]`) and the explicit
/// connection/message scope markers, available with the `ws` feature.
#[cfg(all(feature = "ws", not(target_family = "wasm")))]
pub use crate::scope::{WebsocketConnection, WebsocketMessage};
#[cfg(all(feature = "ws", not(target_family = "wasm")))]
pub use crate::{WebsocketController, WebsocketProtocol, message};
