//! `#[when(<bool expr>)]`: component conditions written as ordinary Rust expressions.
//!
//! A `#[when]` sits **below** a component macro (`#[component]`, `#[service]`,
//! `#[controller]`), which runs first and consumes it: the expression lowers to a trusted
//! condition callback over the inputs derived from its syntax (see [`inputs`]), and stacked
//! attributes combine with AND. The component macro leaves a marker in place of each
//! consumed attribute, so the `when` attribute macro still runs, passes the item through,
//! and keeps the user's `when` import used. Reached any other way — without a component
//! macro or above one — the attribute macro reports a placement error.

mod args;
mod attr;
mod emit;
mod impls;
mod inputs;
mod purity;

pub use attr::expand_attr;
pub(crate) use attr::take;
pub(crate) use emit::Condition;
pub(crate) use impls::{component_input, config_input};

#[cfg(test)]
mod tests;
