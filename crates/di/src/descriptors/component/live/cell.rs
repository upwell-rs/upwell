//! The cells behind a [`Live<T>`](super::Live): the swappable cell `Dep<T>` handles share, and
//! a root's slot over one.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use upwell_live::{Published, Publisher};

/// The cell behind a swappable [`Live<T>`](super::Live): the write and read halves of one
/// `upwell_live` cell. Cloning it shares the cell.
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
///
/// `rebound_instance` is a lock rather than a once-cell because a rebind overwrites it on each
/// attempt until its publish wins: holding the lock across the attempts makes the instance the
/// root keeps the one the winning publish displaced.
pub(super) struct RootSlot<T: ?Sized> {
    pub(super) instance: Arc<T>,
    rebound_instance: Mutex<Option<Arc<T>>>,
    pub(super) cell: OnceLock<SwapCell<T>>,
}

impl<T: ?Sized> RootSlot<T> {
    /// A root's slot over `instance`, with no cell until a `Dep<T>` is read from it.
    pub(super) fn new(instance: Arc<T>) -> Arc<Self> {
        Arc::new(Self {
            instance,
            rebound_instance: Mutex::new(None),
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
        let rebound = self.lock_rebound_instance();

        Arc::clone(rebound.as_ref().unwrap_or(&self.instance))
    }

    /// The instance a rebind keeps for this root. Every write leaves it whole, so a poisoned
    /// lock still holds a valid value.
    fn lock_rebound_instance(&self) -> MutexGuard<'_, Option<Arc<T>>> {
        self.rebound_instance
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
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
    /// Each attempt keeps the instance of the record it read in the root before it publishes,
    /// and the root's lock is held until one wins, so the root keeps the instance the winning
    /// publish displaced and a read that sees the flag also sees it. Once the cell is rebound,
    /// the root keeps the instance of the first rebind.
    pub(super) fn rebind(&self, value: &Arc<T>) {
        let root = self
            .reader
            .current()
            .meta()
            .root
            .as_ref()
            .and_then(Weak::upgrade);
        let mut kept = root.as_deref().map(RootSlot::lock_rebound_instance);

        loop {
            let current = self.reader.current();

            if let Some(kept) = kept.as_mut()
                && !current.meta().rebound
            {
                **kept = Some(Arc::clone(current.value()));
            }

            before_publish();

            if self.publish_after(&current, value, current.meta().rebound()) {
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
    /// The metadata of the next publish of a replace: this record's, carried forward.
    fn carried(&self) -> Self {
        Self {
            rebound: self.rebound,
            root: self.root.clone(),
        }
    }

    /// The metadata of the next publish of a rebind: this record's root, marked rebound.
    fn rebound(&self) -> Self {
        Self {
            rebound: true,
            root: self.root.clone(),
        }
    }
}

/// Runs between an attempt's read of the cell and its publish. Tests use it to land a racing
/// publish in exactly that window; outside tests it does nothing.
fn before_publish() {
    #[cfg(test)]
    race::run();
}

/// The test-only hook [`before_publish`] runs.
#[cfg(test)]
pub(super) mod race {
    use std::cell::RefCell;

    thread_local! {
        static HOOK: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    }

    /// Runs `hook` once, inside the next publish attempt on this thread, after it read the
    /// cell and before it publishes.
    pub(in super::super) fn before_next_publish(hook: impl FnOnce() + 'static) {
        HOOK.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
    }

    /// Takes the hook before running it, so a publish the hook makes runs no hook.
    pub(super) fn run() {
        if let Some(hook) = HOOK.with(|slot| slot.borrow_mut().take()) {
            hook();
        }
    }
}
