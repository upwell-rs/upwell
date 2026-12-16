//! Opening an instance for an entry only when something needs its container:
//! [`ScopeBuilder::open_when_needed`].

use std::any::{Any, TypeId};
use std::sync::Arc;

use upwell_core::Scope;
use upwell_di::ScopeContainer;

use super::builder::reads_seed;
use super::seeds::boxed_seed;
use super::{Builds, EntryScope, OpensUnder, ScopeBuilder, ScopeEndKind, ScopeEntry, open_in};
use crate::runtime::RuntimeView;

impl<S: OpensUnder<P>, P: Scope> ScopeBuilder<'_, S, P> {
    /// Opens the instance to run `entry` as [`open`](Self::open) does, or without an entry as
    /// [`open_default`](Self::open_default) does, unless the entry's plan builds nothing and no
    /// `Current`/`Scoped` accessor it reaches reads the scope (an eager component of the scope
    /// makes every plan build it): then the container opens the
    /// first time something resolves from the returned scope, with this builder's seeds.
    /// Until then, reads that never build see only the scopes it opens under, not the seeds.
    ///
    /// # Errors
    ///
    /// As [`open`](Self::open). Seeds and components of an entry that plans nothing are
    /// checked when the container opens.
    pub async fn open_when_needed(
        self,
        entry: Option<&ScopeEntry<S>>,
    ) -> crate::Result<EntryScope<S>> {
        let (view, parent) = self.target()?;

        self.open_when_needed_on(view, parent, entry).await
    }

    /// Opens the instance to run `entry` as [`open_when_needed`](Self::open_when_needed) does,
    /// adding the seed of type `T` from `source` only when the opening reads it, as
    /// [`open_with_bound_seed`](Self::open_with_bound_seed) does. An entry that plans nothing
    /// reads no seed when it opens, so its container waits without one;
    /// [`ScopeContainer::ensure_seed`] fills it later for a read the opening could not see.
    ///
    /// # Errors
    ///
    /// As [`open_when_needed`](Self::open_when_needed).
    pub async fn open_when_needed_with_bound_seed<T: Any + Send + Sync>(
        mut self,
        entry: &ScopeEntry<S>,
        source: impl FnOnce() -> T,
    ) -> crate::Result<EntryScope<S>> {
        let (view, parent) = self.target()?;

        if !plans_nothing(&view, entry)
            && reads_seed(&view, S::ID, Builds::Entry(entry.id), TypeId::of::<T>())
        {
            self.seeds.push(boxed_seed(source()));
        }

        self.open_when_needed_on(view, parent, Some(entry)).await
    }

    /// Opens the instance under `parent` on `view`, as
    /// [`open_when_needed`](Self::open_when_needed) describes.
    async fn open_when_needed_on(
        self,
        view: RuntimeView,
        parent: Arc<ScopeContainer>,
        entry: Option<&ScopeEntry<S>>,
    ) -> crate::Result<EntryScope<S>> {
        use tracing::Instrument;

        let builds = match entry {
            Some(entry) if plans_nothing(&view, entry) => {
                let (seeds, mut end) = self.into_parts(&view, None, &parent, None);

                end.arm(ScopeEndKind::Released);

                return Ok(EntryScope::deferred(view, parent, entry.id, seeds, end));
            }

            Some(entry) => Builds::Entry(entry.id),
            None => Builds::Everything,
        };
        let plan =
            entry.and_then(|entry| view.scope_plan().layouts.shared_entry(entry.id).cloned());
        let (seeds, mut end) = self.into_parts(&view, None, &parent, None);
        let container = open_in(view, S::ID, parent, builds, seeds)
            .instrument(end.span().clone())
            .await?;

        end.arm(ScopeEndKind::Released);

        let observed = end.retain_in(&container);

        Ok(EntryScope::opened(container, plan, observed))
    }
}

/// Whether the plan `view` prepared for `entry` builds nothing and no invocation-context
/// accessor it reaches reads the scope, so its container may wait for a first resolution.
fn plans_nothing<S: Scope>(view: &RuntimeView, entry: &ScopeEntry<S>) -> bool {
    view.scope_plan()
        .layouts
        .entry(entry.id)
        .is_some_and(|plan| plan.is_empty() && !plan.is_accessed())
}
