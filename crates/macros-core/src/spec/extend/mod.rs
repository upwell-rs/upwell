//! The protocol author's seam: what a protocol hands the spec expansion, and what it gets back.

mod context;
mod op;
mod protocol;

pub use context::SpecContext;
pub use op::{OpTypes, SpecOp, SpecShape};
pub use protocol::{ParseSpecMethod, SpecProtocol};

#[cfg(test)]
pub(super) mod tests;
