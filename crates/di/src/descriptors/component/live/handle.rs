//! [`Live<T>`], the slot handle behind `Dep<T>`, and the [`LiveRef`] guard its reads return.

use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::Arc;

use upwell_live::LiveGuard;

use super::cell::{CellMeta, RootSlot, SwapCell};
use super::erased::LiveCell;
use crate::descriptors::component::Injectable;

/// A shared, swappable cell holding the current `Arc<T>` instance — the interior
/// mutability primitive behind [`Dep<T>`] (and `Cfg<T>` in the config layer).
///
/// Backed by an [`upwell_live`] cell: every clone shares one cell, so a
/// [`replace`](Self::replace) is observed by all clones, while [`snapshot`](Self::snapshot)
/// and [`get`](Self::get) pin the generation current at the call. This is what lets a
/// config reload swap a component (or config value) in place without recreating its
/// consumers.
pub struct Live<T: ?Sized> {
    inner: Slot<T>,
}

/// What a [`Live<T>`] holds: a swappable cell, a root's slot over one, or a fixed instance
/// stored in a scope below the root, which no transition ever rebinds.
enum Slot<T: ?Sized> {
    Swappable(SwapCell<T>),
    Rooted(Arc<RootSlot<T>>),
    Fixed(Arc<T>),
}

/// A reloadable dependency handle: a stable handle to a component slot whose
/// instance may be swapped at runtime (e.g. by a config reload).
///
/// A `Dep<T>` field keeps working across a swap, observing the new instance on its
/// next read; existing snapshots keep the old instance alive until dropped. It is
/// the same primitive as [`Live<T>`] — an alias chosen at the injection site to opt
/// into live, rather than fixed `Arc<T>`, semantics.
pub type Dep<T> = Live<T>;

/// A guard pinning one generation of a [`Live<T>`], dereferencing to `T`. Holding it
/// keeps observing the generation current when [`get`](Live::get) was called; it
/// borrows the `Live`, discouraging holding it across a long await (which would pin
/// the old instance and delay a reload). Returned by both [`Dep<T>`] and `Cfg<T>`.
pub struct LiveRef<'a, T: ?Sized> {
    pinned: Pinned<'a, T>,
}

/// The instance a [`LiveRef`] pins.
enum Pinned<'a, T: ?Sized> {
    Guard(LiveGuard<T, CellMeta<T>>, PhantomData<&'a Live<T>>),
    Fixed(&'a T),
}

impl<T: ?Sized> Deref for LiveRef<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        match &self.pinned {
            Pinned::Guard(guard, _) => guard,
            Pinned::Fixed(value) => value,
        }
    }
}

impl<T: ?Sized + Send + Sync + 'static> Clone for Live<T> {
    fn clone(&self) -> Self {
        let inner = match &self.inner {
            Slot::Swappable(cell) => Slot::Swappable(cell.clone()),
            Slot::Rooted(slot) => Slot::Rooted(Arc::clone(slot)),
            Slot::Fixed(value) => Slot::Fixed(Arc::clone(value)),
        };

        Self { inner }
    }
}

impl<T: ?Sized + Send + Sync + 'static> fmt::Debug for Live<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Live").finish_non_exhaustive()
    }
}

impl<T: ?Sized + Send + Sync + 'static> Live<T> {
    /// Wraps an instance in a fresh slot. Each call creates an independent cell, so
    /// this is the seam where a constructed instance becomes reloadable.
    pub fn new(value: Arc<T>) -> Self {
        Self {
            inner: Slot::Swappable(SwapCell::new(value, None)),
        }
    }

    /// Holds a singleton in a root's slot, whose instance stays the root's own after a
    /// transition republishes the cell its `Dep<T>` handles share.
    pub(crate) fn rooted(value: Arc<T>) -> Self {
        Self {
            inner: Slot::Rooted(RootSlot::new(value)),
        }
    }

    /// Holds an instance stored in a scope below the root. Nothing republishes such an
    /// instance, so it needs no cell: reads clone the `Arc`.
    pub(crate) fn fixed(value: Arc<T>) -> Self {
        Self {
            inner: Slot::Fixed(value),
        }
    }

    /// Publishes a new instance into the slot. Every clone of this `Live` (every
    /// `Dep<T>` derived from it) observes the new value on its next read — the
    /// swap a config reload performs at commit.
    ///
    /// Every `Live` a caller can obtain is swappable: a `Dep<T>` read from a fixed slot
    /// gets its own cell. Replacing a fixed slot's own storage is a container bug, which
    /// debug builds report and release builds ignore.
    pub fn replace(&self, value: Arc<T>) {
        match self.swap_cell() {
            Some(cell) => cell.replace(&value),
            None => debug_assert!(false, "a fixed slot's storage was replaced"),
        }
    }

    /// Publishes a later generation's instance into a cell a transition rebinds, so the root
    /// slot over it keeps reading the instance the cell held until then.
    pub(super) fn rebind(&self, value: Arc<T>) {
        match self.swap_cell() {
            Some(cell) => cell.rebind(&value),
            None => debug_assert!(false, "a fixed slot's storage was rebound"),
        }
    }

    /// Whether both handles share one cell, or are the same fixed instance.
    pub(super) fn shares_cell_with(&self, other: &Self) -> bool {
        match (self.swap_cell(), other.swap_cell()) {
            (Some(cell), Some(other)) => cell.ptr_eq(other),
            (None, None) => match (&self.inner, &other.inner) {
                (Slot::Fixed(value), Slot::Fixed(other)) => Arc::ptr_eq(value, other),
                _ => false,
            },
            _ => false,
        }
    }

    /// The cell this slot shares, created for a root's slot on the first call. A fixed slot
    /// has none.
    pub(super) fn swap_cell(&self) -> Option<&SwapCell<T>> {
        match &self.inner {
            Slot::Swappable(cell) => Some(cell),
            Slot::Rooted(slot) => Some(slot.cell()),
            Slot::Fixed(_) => None,
        }
    }

    /// The instance a scope storing this slot holds. A root's slot reads its cell until a
    /// transition republishes the cell, and its own instance from then on.
    ///
    /// The instance and the rebound flag come from one publish, so a read that saw the
    /// later instance also sees the flag.
    fn stored_instance(&self) -> Arc<T> {
        match &self.inner {
            Slot::Rooted(slot) => {
                let Some(cell) = slot.cell.get() else {
                    return Arc::clone(&slot.instance);
                };
                let current = cell.reader.current();

                match current.meta().rebound_from() {
                    Some(displaced) => slot.own_instance(displaced),
                    None => Arc::clone(current.value()),
                }
            }
            Slot::Swappable(_) | Slot::Fixed(_) => self.snapshot(),
        }
    }

    /// An owned `Arc` snapshot of the current instance — stable once taken. Prefer
    /// this over [`get`](Self::get) for anything held across an `.await`.
    pub fn snapshot(&self) -> Arc<T> {
        match &self.inner {
            Slot::Swappable(cell) => cell.reader.snapshot(),
            Slot::Rooted(slot) => match slot.cell.get() {
                Some(cell) => cell.reader.snapshot(),
                None => Arc::clone(&slot.instance),
            },
            Slot::Fixed(value) => Arc::clone(value),
        }
    }

    /// A guard pinning the current instance, dereferencing to `T`, for short
    /// synchronous reads.
    pub fn get(&self) -> LiveRef<'_, T> {
        let pinned = match &self.inner {
            Slot::Swappable(cell) => Pinned::Guard(cell.reader.get(), PhantomData),
            Slot::Rooted(slot) => match slot.cell.get() {
                Some(cell) => Pinned::Guard(cell.reader.get(), PhantomData),
                None => Pinned::Fixed(slot.instance.as_ref()),
            },
            Slot::Fixed(value) => Pinned::Fixed(value.as_ref()),
        };

        LiveRef { pinned }
    }

    /// A `Live` of the same kind as this one, holding `value`: how a provider alias keeps
    /// the storage kind of the instance it aliases.
    pub(crate) fn with_value<U: ?Sized + Send + Sync + 'static>(&self, value: Arc<U>) -> Live<U> {
        match &self.inner {
            Slot::Swappable(_) => Live::new(value),
            Slot::Rooted(_) => Live::rooted(value),
            Slot::Fixed(_) => Live::fixed(value),
        }
    }

    /// A handle sharing this slot's cell. A fixed slot has none, so the handle gets a
    /// cell of its own, which nothing republishes either.
    fn share(&self) -> Self {
        match &self.inner {
            Slot::Swappable(_) => self.clone(),
            Slot::Rooted(slot) => Self {
                inner: Slot::Swappable(slot.cell().clone()),
            },
            Slot::Fixed(value) => Self::new(Arc::clone(value)),
        }
    }

    /// The handle a transition republishes, when this slot is swappable.
    fn cell(&self) -> Option<LiveCell> {
        match &self.inner {
            Slot::Swappable(_) | Slot::Rooted(_) => Some(LiveCell::of(&self.share())),
            Slot::Fixed(_) => None,
        }
    }
}

impl<T: ?Sized + Send + Sync + 'static> Injectable for Dep<T> {
    type Target = T;
    type Stored = Live<T>;

    fn into_stored(self) -> Live<T> {
        self
    }

    fn from_stored(stored: &Live<T>) -> Self {
        stored.share()
    }

    fn live_cell(stored: &Live<T>) -> Option<LiveCell> {
        stored.cell()
    }
}

impl<T: ?Sized + Send + Sync + 'static> Injectable for Arc<T> {
    type Target = T;
    type Stored = Live<T>;

    fn into_stored(self) -> Live<T> {
        Live::rooted(self)
    }

    fn into_fixed(self) -> Live<T> {
        Live::fixed(self)
    }

    fn from_stored(stored: &Live<T>) -> Self {
        stored.stored_instance()
    }

    fn snapshot_stored(stored: &Live<T>) -> Option<Live<T>> {
        Some(Live::rooted(stored.stored_instance()))
    }

    fn live_cell(stored: &Live<T>) -> Option<LiveCell> {
        stored.cell()
    }
}
