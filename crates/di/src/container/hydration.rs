//! Hydrating the deferred dependencies a group of on-demand builds captures.

use std::sync::Arc;

use super::{ScopeContainer, ScopeResolverSlot};
use crate::descriptors::component::SlotStore;

/// The deferred dependencies one group of on-demand builds captures, hydrated against
/// `container` when the group finishes or, if it is cancelled, when it is dropped. `store`
/// counts the group as building from its start until it is dropped.
pub(super) struct Hydration<'a> {
    pub(super) group: ScopeResolverSlot,
    container: &'a Arc<ScopeContainer>,
    store: &'a SlotStore,
    finished: bool,
}

impl<'a> Hydration<'a> {
    pub(super) fn new(container: &'a Arc<ScopeContainer>, store: &'a SlotStore) -> Self {
        store.begin_group();

        Self {
            group: ScopeResolverSlot::default(),
            container,
            store,
            finished: false,
        }
    }

    /// Hydrates the group's deferred dependencies once every slot of the group is built.
    pub(super) fn finish(&mut self) -> crate::Result<()> {
        self.finished = true;

        self.group.attach(self.container)
    }
}

impl Drop for Hydration<'_> {
    // The attach error is ignored because a cancelled group reports to no one; a dependency left
    // unhydrated here is read on first access instead.
    fn drop(&mut self) {
        if !self.finished {
            let _ = self.group.attach(self.container);
        }

        self.store.end_group();
    }
}
