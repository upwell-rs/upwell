//! The cells behind a [`Live<T>`](super::Live): the swappable cell `Dep<T>` handles share, and
//! a root's slot over one.

use std::sync::{Arc, OnceLock, Weak};

use upwell_live::{Published, Publisher};

/// The cell behind a swappable [`Live<T>`](super::Live): the write and read halves of one `upwell_live`
/// cell. Cloning it shares the cell.
pub(super) struct SwapCell<T: ?Sized> {
    publisher: Publisher<T, CellMeta<T>>,
    pub(super) reader: upwell_live::Live<T, CellMeta<T>>,
}

/// What a [`SwapCell`] publishes with each instance: whether a transition has republished the
/// cell, and the root slot it was created for, if any.
///
/// Publishing it with the instance means a read sees an instance and the flag of one publish,
/// and every later publish carries both forward.
pub(super) struct CellMeta<T: ?Sized> {
    pub(super) rebound: bool,
    root: Option<Weak<RootSlot<T>>>,
}

/// A root's slot: the instance the root holds, and the swappable cell `Dep<T>` handles share,
/// created when the first one is read.
///
/// A retained consumer's `Dep<T>` shares the cell of the root that built it, so a later
/// transition republishes the cell of a root it displaced. Reads through that root's storage
/// then keep returning the root's own instance, so the displaced generation, and the scopes
/// still open on it, never see a later generation's instance. That is the instance the cell
/// held when the transition rebound it, so a `Dep::replace` made before it stays visible. The
/// root holds both instances and the cell only refers back to the root, so they are released
/// with the root, not with the consumer holding the cell.
pub(super) struct RootSlot<T: ?Sized> {
    pub(super) instance: Arc<T>,
    rebound_instance: OnceLock<Arc<T>>,
    pub(super) cell: OnceLock<SwapCell<T>>,
}

impl<T: ?Sized> RootSlot<T> {
    /// A root's slot over `instance`, with no cell until a `Dep<T>` is read from it.
    pub(super) fn new(instance: Arc<T>) -> Arc<Self> {
        Arc::new(Self {
            instance,
            rebound_instance: OnceLock::new(),
            cell: OnceLock::new(),
        })
    }

    /// The cell `Dep<T>` handles read from this root share, created on the first call.
    pub(super) fn cell(self: &Arc<Self>) -> &SwapCell<T> {
        self.cell
            .get_or_init(|| SwapCell::new(Arc::clone(&self.instance), Some(Arc::downgrade(self))))
    }

    /// The instance reads through this root return once its cell is rebound.
    pub(super) fn own_instance(&self) -> Arc<T> {
        Arc::clone(self.rebound_instance.get().unwrap_or(&self.instance))
    }
}

impl<T: ?Sized> SwapCell<T> {
    pub(super) fn new(value: Arc<T>, root: Option<Weak<RootSlot<T>>>) -> Self {
        let publisher = Publisher::new(
            value,
            CellMeta {
                rebound: false,
                root,
            },
        );
        let reader = publisher.reader();

        Self { publisher, reader }
    }

    /// Publishes `value` at the next generation, carrying the root and the rebound flag
    /// forward, and setting the flag when `rebound` is true.
    ///
    /// A racing publish makes [`Publisher::publish`] refuse the record built for the
    /// generation it displaced, so the loop rebuilds it from the record now current and no
    /// publish drops the flag another one set.
    pub(super) fn publish(&self, value: &Arc<T>, rebound: bool) {
        loop {
            let current = self.reader.current();
            let meta = CellMeta {
                rebound: rebound || current.meta().rebound,
                root: current.meta().root.clone(),
            };
            let generation = current
                .generation()
                .checked_add(1)
                .expect("a cell's generation is below u64::MAX");

            if self.publisher.publish(Arc::new(Published::new(
                generation,
                Arc::clone(value),
                meta,
            ))) {
                return;
            }
        }
    }

    /// Republishes the cell for a transition, so the root slot it was created for keeps
    /// reading the instance the cell held until then.
    ///
    /// The root keeps that instance before the flag is published, so a read that sees the
    /// flag also sees it.
    pub(super) fn rebind(&self, value: &Arc<T>) {
        let current = self.reader.current();

        if let Some(root) = current.meta().root.as_ref().and_then(Weak::upgrade) {
            root.rebound_instance
                .get_or_init(|| Arc::clone(current.value()));
        }

        self.publish(value, true);
    }

    /// Whether both handles share one cell.
    pub(super) fn ptr_eq(&self, other: &Self) -> bool {
        self.publisher.ptr_eq(&other.publisher)
    }
}

impl<T: ?Sized> Clone for SwapCell<T> {
    fn clone(&self) -> Self {
        Self {
            publisher: self.publisher.clone(),
            reader: self.reader.clone(),
        }
    }
}
