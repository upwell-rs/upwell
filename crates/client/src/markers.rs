//! Target-conditional thread-safety markers.
//!
//! Natively the client contract keeps its `Send`/`Sync` guarantees; on `wasm32-unknown-unknown`
//! the futures a `fetch` backend produces are `!Send`, so the bounds relax to a no-op there. Only
//! the unary path uses these: streaming stays `Send`, its impls are native-only.

/// `Send` on every target except `wasm`, where it is an unconstrained no-op.
#[cfg(not(target_family = "wasm"))]
pub trait MaybeSend: Send {}
#[cfg(not(target_family = "wasm"))]
impl<T: Send> MaybeSend for T {}

/// On `wasm` a `fetch` future is `!Send`; the bound must not require `Send`.
#[cfg(target_family = "wasm")]
pub trait MaybeSend {}
#[cfg(target_family = "wasm")]
impl<T> MaybeSend for T {}

/// `Sync` on every target except `wasm`, where it is an unconstrained no-op.
#[cfg(not(target_family = "wasm"))]
pub trait MaybeSync: Sync {}
#[cfg(not(target_family = "wasm"))]
impl<T: Sync> MaybeSync for T {}

/// On `wasm` the transport holds `!Sync` JS handles; the bound must not require `Sync`.
#[cfg(target_family = "wasm")]
pub trait MaybeSync {}
#[cfg(target_family = "wasm")]
impl<T> MaybeSync for T {}
