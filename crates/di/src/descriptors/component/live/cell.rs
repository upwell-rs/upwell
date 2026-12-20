//! The cells behind a [`Live<T>`](super::Live): the swappable cell `Dep<T>` handles share, and
//! a root's slot over one.

use std::sync::{Arc, OnceLock, Weak};

use upwell_live::{Published, Publisher};

/// The cell behind a swappable [`Live<T>`](super::Live): the write and read halves of one
/// `upwell_live` cell. Cloning it shares the cell.
pub(super) struct SwapCell<T: ?Sized> {
    publisher: Publisher<T, CellMeta<T>>,
    pub(super) reader: upwell_live::Live<T, CellMeta<T>>,
}

/// What a [`SwapCell`] publishes with each instance: the instance the first transition that
/// republished the cell displaced, once one has, and the root slot the cell was created for, if
/// any.
///
/// Publishing it with the instance means a read sees an instance and the rebound state of one
/// publish, and every later publish carries both forward. Both are weak, so the cell keeps
/// neither the root nor the displaced instance alive.
pub(super) struct CellMeta<T: ?Sized> {
    rebound_from: Option<Weak<T>>,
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

    /// The instance reads through this root return once its cell is rebound, given the
    /// instance the rebind displaced.
    ///
    /// The rebind keeps that instance in the root only after its publish wins, so a read in
    /// between finds it through `displaced`, which the rebind holds alive until it has kept it.
    pub(super) fn own_instance(&self, displaced: &Weak<T>) -> Arc<T> {
        self.rebound_instance
            .get()
            .cloned()
            .or_else(|| displaced.upgrade())
            .unwrap_or_else(|| Arc::clone(&self.instance))
    }
}

impl<T: ?Sized> SwapCell<T> {
    pub(super) fn new(value: Arc<T>, root: Option<Weak<RootSlot<T>>>) -> Self {
        let publisher = Publisher::new(
            value,
            CellMeta {
                rebound_from: None,
                root,
            },
        );
        let reader = publisher.reader();

        Self { publisher, reader }
    }

    /// Publishes `value` at the next generation, carrying the rebound flag and the root
    /// forward.
    pub(super) fn replace(&self, value: &Arc<T>) {
        loop {
            let current = self.reader.current();

            before_publish();

            if self.publish_after(&current, value, current.meta().carried()) {
                return;
            }
        }
    }

    /// Republishes the cell for a transition, so the root slot it was created for keeps
    /// reading the instance the cell held until then.
    ///
    /// The publish that first marks the cell rebound records, weakly, the instance of the
    /// record it displaced, and only then keeps that instance in the root, so no lock is held
    /// while publishing. A later rebind leaves the instance the first one kept.
    pub(super) fn rebind(&self, value: &Arc<T>) {
        loop {
            let current = self.reader.current();

            before_publish();

            if self.publish_after(&current, value, current.meta().rebound_by(current.value())) {
                if current.meta().rebound_from.is_none() {
                    keep_for_root(&current);
                }

                return;
            }
        }
    }

    /// Publishes `value` with `meta` at the generation after `current`'s, and returns whether
    /// it was stored.
    ///
    /// Every publish of the cell goes through here, one generation at a time, so a racing
    /// publish makes [`Publisher::publish`] refuse a record built for the generation it
    /// displaced. A stored record therefore displaced `current` itself, and the caller
    /// rebuilds from the record now current when it was refused.
    fn publish_after(
        &self,
        current: &Published<T, CellMeta<T>>,
        value: &Arc<T>,
        meta: CellMeta<T>,
    ) -> bool {
        let generation = current
            .generation()
            .checked_add(1)
            .expect("a cell's generation is below u64::MAX");

        self.publisher.publish(Arc::new(Published::new(
            generation,
            Arc::clone(value),
            meta,
        )))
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

impl<T: ?Sized> CellMeta<T> {
    /// The instance the first rebind of the cell displaced, once one has published.
    pub(super) fn rebound_from(&self) -> Option<&Weak<T>> {
        self.rebound_from.as_ref()
    }

    /// The metadata of the next publish of a replace: this record's, carried forward.
    fn carried(&self) -> Self {
        Self {
            rebound_from: self.rebound_from.clone(),
            root: self.root.clone(),
        }
    }

    /// The metadata of the next publish of a rebind that displaces `displaced`: this record's
    /// root, marked rebound from `displaced` unless an earlier rebind already marked it.
    fn rebound_by(&self, displaced: &Arc<T>) -> Self {
        Self {
            rebound_from: self
                .rebound_from
                .clone()
                .or_else(|| Some(Arc::downgrade(displaced))),
            root: self.root.clone(),
        }
    }
}

/// Keeps the instance of `displaced`, the record the first rebind's publish displaced, in the
/// root the cell was created for. `displaced` holds the instance alive until then.
fn keep_for_root<T: ?Sized>(displaced: &Published<T, CellMeta<T>>) {
    #[cfg(test)]
    race::run(race::Point::BeforeKeep);

    if let Some(root) = displaced.meta().root.as_ref().and_then(Weak::upgrade) {
        root.rebound_instance
            .get_or_init(|| Arc::clone(displaced.value()));
    }
}

/// Runs between an attempt's read of the cell and its publish. Tests use it to land a racing
/// publish in exactly that window; outside tests it does nothing.
fn before_publish() {
    #[cfg(test)]
    race::run(race::Point::BeforePublish);
}

#[cfg(test)]
pub(super) mod race;
