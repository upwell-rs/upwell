//! The live slot primitive behind `Dep<T>`, and the type-erased cell handles runtime
//! transitions use to republish the slots retained consumers hold.

mod cell;
mod erased;
mod handle;
#[cfg(test)]
mod race;

pub use erased::{LiveCell, LiveRebind};
pub use handle::{Dep, Live, LiveRef};

#[cfg(test)]
mod tests;
