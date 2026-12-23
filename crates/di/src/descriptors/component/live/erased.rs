//! [`LiveCell`], the type-erased handle runtime transitions use to republish the cells
//! retained consumers hold, and the [`LiveRebind`] it prepares.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use super::handle::Live;

/// A type-erased handle onto one shared [`Live<T>`] cell.
///
/// Runtime transitions use it to republish the exact cell a retained consumer's
/// `Dep<T>` field shares, without knowing `T`. Cloning the handle shares the cell.
#[doc(hidden)]
#[derive(Clone)]
pub struct LiveCell {
    cell: Arc<dyn ErasedLive>,
}

/// One prepared, infallible republication of a [`LiveCell`].
///
/// Preparing it is the only fallible step; [`commit`](Self::commit) only swaps the
/// cell's value, so it can run inside a terminal publication. Dropping it without
/// committing leaves the cell untouched.
#[doc(hidden)]
pub struct LiveRebind {
    commit: Box<dyn FnOnce() + Send>,
}

/// The typed operations a [`LiveCell`] erases.
trait ErasedLive: Send + Sync {
    fn as_any(&self) -> &dyn Any;

    fn rebind_from(&self, source: &dyn Any) -> Option<LiveRebind>;

    fn same_cell(&self, other: &dyn Any) -> bool;
}

impl<T: ?Sized + Send + Sync + 'static> ErasedLive for Live<T> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn rebind_from(&self, source: &dyn Any) -> Option<LiveRebind> {
        let value = source.downcast_ref::<Live<T>>()?.snapshot();
        self.swap_cell()?;
        let cell = self.clone();

        Some(LiveRebind {
            commit: Box::new(move || cell.rebind(value)),
        })
    }

    fn same_cell(&self, other: &dyn Any) -> bool {
        other
            .downcast_ref::<Live<T>>()
            .is_some_and(|other| self.shares_cell_with(other))
    }
}

impl LiveCell {
    /// A handle onto the cell `live` shares.
    pub fn of<T: ?Sized + Send + Sync + 'static>(live: &Live<T>) -> Self {
        Self {
            cell: Arc::new(live.clone()),
        }
    }

    /// Prepares republishing this cell with the value `source` currently holds.
    ///
    /// `None` when the two cells hold different types.
    pub fn rebind_to(&self, source: &LiveCell) -> Option<LiveRebind> {
        self.cell.rebind_from(source.cell.as_any())
    }

    /// Whether both handles share one underlying cell.
    pub fn same_cell(&self, other: &LiveCell) -> bool {
        self.cell.same_cell(other.cell.as_any())
    }
}

impl fmt::Debug for LiveCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveCell").finish_non_exhaustive()
    }
}

impl LiveRebind {
    /// Publishes the prepared value into the cell.
    pub fn commit(self) {
        (self.commit)();
    }
}

impl fmt::Debug for LiveRebind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveRebind").finish_non_exhaustive()
    }
}
