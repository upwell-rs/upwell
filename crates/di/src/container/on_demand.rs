//! Building, when something resolves them, the slots a scope's opening left out.

use std::any::TypeId;
use std::sync::Arc;

use tracing::debug;
use upwell_core::{Cardinality, DependencyDescriptor, ResolutionMode, ScopeId, ScopeKey};

use super::{ScopeContainer, ScopeResolverSlot};
use crate::descriptors::component::{
    ComponentConstructionContext, HandleStorage, Running, SlotStore,
};
use crate::descriptors::{BoxedComponent, ComponentFactoryDescriptor};
use crate::layout::{DepRef, EagerSelection, PlannedDependency, SlotIdx, SlotLayout};
use crate::registry::selection::selects_direct_component;

/// The deferred dependencies one group of on-demand builds captures, hydrated against
/// `container` when the group finishes or, if it is cancelled, when it is dropped. `store`
/// counts the group as building from its start until it is dropped.
struct Hydration<'a> {
    group: ScopeResolverSlot,
    container: &'a Arc<ScopeContainer>,
    store: &'a SlotStore,
    finished: bool,
}

impl<'a> Hydration<'a> {
    fn new(container: &'a Arc<ScopeContainer>, store: &'a SlotStore) -> Self {
        store.begin_group();

        Self {
            group: ScopeResolverSlot::default(),
            container,
            store,
            finished: false,
        }
    }

    /// Hydrates the group's deferred dependencies once every slot of the group is built.
    fn finish(&mut self) -> crate::Result<()> {
        self.finished = true;

        self.group.attach(self.container)
    }
}

impl Drop for Hydration<'_> {
    fn drop(&mut self) {
        if !self.finished {
            // A cancelled group reports to no one; a dependency left unhydrated here is read
            // on first access instead.
            let _ = self.group.attach(self.container);
        }

        self.store.end_group();
    }
}

impl ScopeContainer {
    /// Builds every slot holding `target` (the component itself or every provider of the
    /// trait) in this scope and the scopes it was opened under that their openings left out,
    /// with the slots those depend on.
    ///
    /// Each slot is built once per scope instance, on the runtime generation the instance
    /// opened under, even when several resolutions ask for it at once.
    pub(crate) async fn ensure(self: &Arc<Self>, target: TypeId) -> crate::Result<()> {
        let mut current = Some(self);

        while let Some(container) = current {
            container.ensure_local(target).await?;
            current = container.parent.as_ref();
        }

        Ok(())
    }

    /// Builds, where its scope's opening left it out, what resolving `target` with
    /// `resolution` reads: for one value, the provider runtime selection picks for it and
    /// `qualifier`, or else, unqualified, the component `target` names; for a keyed map, the
    /// provider winning each qualifier; for a collection, every provider of the trait.
    pub(crate) async fn ensure_for(
        self: &Arc<Self>,
        target: TypeId,
        qualifier: Option<&str>,
        cardinality: Cardinality,
        resolution: ResolutionMode,
    ) -> crate::Result<()> {
        let can_access = |scope| self.can_access(scope);

        if cardinality == Cardinality::Collection {
            return self.ensure(target).await;
        }

        if cardinality == Cardinality::Keyed {
            let winners =
                self.registry
                    .selected_runtime_keyed(target, resolution, self.scope, &can_access);

            for provider in winners {
                self.ensure_component(provider.concrete_ty.type_id).await?;
            }

            return Ok(());
        }

        let selected = self.registry.selected_runtime_provider(
            target,
            qualifier,
            resolution,
            self.scope,
            &can_access,
        );

        match selected {
            Some(provider) => self.ensure_component(provider.concrete_ty.type_id).await,
            None if selects_direct_component(qualifier) => self.ensure_component(target).await,
            None => Ok(()),
        }
    }

    /// Builds, where the openings on this scope's chain left them out, what the eager and
    /// deferred edges in `dependencies` resolve to, so a factory run outside the scope's slots,
    /// such as a [`Fresh`](crate::Fresh) rebuild, or a handle extracted against the open scope
    /// reads them built. A deferred handle hydrates against the open scope at once, so its
    /// target must be built first. Lazy, fresh, current and config edges build nothing up
    /// front.
    pub(crate) async fn ensure_dependencies(
        self: &Arc<Self>,
        dependencies: &[DependencyDescriptor],
    ) -> crate::Result<()> {
        for dependency in dependencies {
            let builds_target = matches!(
                dependency.resolution,
                ResolutionMode::Eager | ResolutionMode::Deferred
            );

            if !dependency.config && builds_target {
                self.ensure_for(
                    dependency.ty.type_id,
                    dependency.qualifier,
                    dependency.cardinality,
                    dependency.resolution,
                )
                .await?;
            }
        }

        Ok(())
    }

    /// Builds the component of type `component` and the slots it reads, where its scope's
    /// opening on this scope's chain left it out.
    pub(crate) async fn ensure_component(self: &Arc<Self>, component: TypeId) -> crate::Result<()> {
        let mut current = Some(self);

        while let Some(container) = current {
            let missing = container.missing(|layout, visit| {
                if let Some(slot) = layout.slot_of(component) {
                    visit(slot);
                }
            });

            if let Some((layout, needed)) = missing {
                return container.build_missing(&layout, &needed).await;
            }

            current = container.parent.as_ref();
        }

        Ok(())
    }

    /// Builds the slots of the scopes `start` belongs to, itself included, that
    /// `dependencies` read from an enclosing scope, directly or as one provider of a
    /// collection.
    pub(crate) async fn ensure_ancestor_sources(
        start: Option<&Arc<Self>>,
        dependencies: &[PlannedDependency],
    ) -> crate::Result<()> {
        let Some(start) = start else {
            return Ok(());
        };

        for dependency in dependencies {
            match &dependency.source {
                DepRef::Ancestor { layout, at } => {
                    start.ensure_in(layout.scope().id(), at.slot).await?;
                }

                DepRef::Many(provided) => {
                    for entry in provided.iter() {
                        if let DepRef::Ancestor { layout, at } = &entry.source {
                            start.ensure_in(layout.scope().id(), at.slot).await?;
                        }
                    }
                }

                _ => {}
            }
        }

        Ok(())
    }

    /// Builds `slot` of the container of `scope` on this scope's chain, with the slots it
    /// reads, when that container's opening left it out. Checking costs no allocation; only a
    /// build is boxed.
    async fn ensure_in(self: &Arc<Self>, scope: ScopeId, slot: SlotIdx) -> crate::Result<()> {
        let Some(ancestor) = self.in_chain(scope) else {
            return Ok(());
        };
        let Some((layout, needed)) = ancestor.missing(|_, visit| visit(slot)) else {
            return Ok(());
        };

        Box::pin(ancestor.build_missing(&layout, &needed)).await
    }

    async fn ensure_local(self: &Arc<Self>, target: TypeId) -> crate::Result<()> {
        let Some((layout, needed)) =
            self.missing(|layout, visit| layout.for_each_target_slot(target, visit))
        else {
            return Ok(());
        };

        self.build_missing(&layout, &needed).await
    }

    /// The layout of this scope and the slots to build so every slot `slots` visits is built,
    /// or `None` when they all are.
    ///
    /// While a group of on-demand builds is building slots of this scope, a built slot counts
    /// as built only with every slot it reads, so a slot whose group still builds what its
    /// deferred dependencies read waits for that group to build them.
    fn missing(
        &self,
        slots: impl FnOnce(&SlotLayout, &mut dyn FnMut(SlotIdx)),
    ) -> Option<(Arc<SlotLayout>, Vec<bool>)> {
        let store = self.store.slots()?;
        let layout = store.layout();
        let can_access = |_: ScopeKey, dependency: ScopeKey| self.can_access(dependency);
        let selector = EagerSelection {
            selection: &self.registry.selection,
            can_access: &can_access,
        };
        let mut needed: Option<Vec<bool>> = None;

        slots(layout, &mut |slot| {
            if layout.spec(slot).factory.is_some() && !(store.is_built(slot) && store.is_settled())
            {
                let needed = needed.get_or_insert_with(|| vec![false; layout.len()]);

                layout.include(&selector, slot, needed);
            }
        });

        let needed = needed?;

        store
            .builds_any(&needed)
            .then(|| (Arc::clone(layout), needed))
    }

    /// Builds the slots in `needed` that are still empty, in layout order, so each reads
    /// dependencies built before it.
    ///
    /// The slots form one group: deferred dependencies their factories capture are hydrated
    /// once all of them are built, so a deferred cycle left out of the opening is built as a
    /// unit. When a build fails or is cancelled, the slots built before it are still hydrated;
    /// a deferred dependency whose target was left unbuilt reads it on first access once built.
    async fn build_missing(
        self: &Arc<Self>,
        layout: &SlotLayout,
        needed: &[bool],
    ) -> crate::Result<()> {
        let store = self
            .store
            .slots()
            .expect("a scope building left-out slots was opened from a layout");
        let mut hydration = Hydration::new(self, store);
        let built = self
            .build_group(store, layout, needed, &hydration.group)
            .await;
        let hydrated = hydration.finish();

        built.and(hydrated)
    }

    /// Builds the slots in `needed` that are still empty in `store`, registering their
    /// deferred dependencies with `group`.
    async fn build_group(
        self: &Arc<Self>,
        store: &SlotStore,
        layout: &SlotLayout,
        needed: &[bool],
        group: &ScopeResolverSlot,
    ) -> crate::Result<()> {
        for (index, spec) in layout.slots().iter().enumerate() {
            let slot = SlotIdx::new(index);

            if !needed[index] || store.is_built(slot) {
                continue;
            }

            let Some(factory) = spec.factory else {
                continue;
            };

            Self::ensure_ancestor_sources(self.parent.as_ref(), &spec.dependencies).await?;
            store
                .build_later(
                    slot,
                    self.build_slot(
                        slot,
                        spec.component.name,
                        factory,
                        layout.kind().handle_storage(),
                        group.clone(),
                    ),
                )
                .await?;
        }

        Ok(())
    }

    /// Runs the factory of `slot` against this open scope, storing the handle it builds as
    /// `storage` says and hydrating its deferred dependencies with `group`.
    async fn build_slot(
        self: &Arc<Self>,
        slot: SlotIdx,
        component: &'static str,
        factory: &ComponentFactoryDescriptor,
        storage: HandleStorage,
        group: ScopeResolverSlot,
    ) -> crate::Result<BoxedComponent> {
        debug!(
            target: "upwell::di",
            component,
            scope = self.scope.name(),
            "constructing component on demand"
        );

        let mut cx = ComponentConstructionContext::new_with_slot(
            self.scope,
            self.parent.clone(),
            Arc::clone(&self.registry),
            self.inherited_resolvers(),
            self.slot.clone(),
        );

        cx.use_opened(Arc::clone(self));
        cx.store_handles(storage);
        cx.set_running(Running::Slot(slot));
        cx.hydrate_with(group);

        factory.build(&mut cx).await
    }

    /// Whether no group of on-demand builds is building slots of this scope or the scopes it
    /// opens under.
    pub(crate) fn is_settled(&self) -> bool {
        let mut current = Some(self);

        while let Some(container) = current {
            if !container.store.slots().is_none_or(SlotStore::is_settled) {
                return false;
            }

            current = container.parent.as_deref();
        }

        true
    }

    /// What `read` reads from this scope's built slots without building any, kept only when
    /// no group of on-demand builds on this chain may still build what it reads: a built slot
    /// whose group is still building can capture deferred dependencies on slots not built yet.
    pub(crate) fn read_settled<H>(&self, read: impl FnOnce(&Self) -> Option<H>) -> Option<H> {
        read(self).filter(|_| self.is_settled())
    }

    /// The container of `scope` among this scope and the scopes it was opened under.
    fn in_chain(self: &Arc<Self>, scope: ScopeId) -> Option<&Arc<ScopeContainer>> {
        let mut current = Some(self);

        while let Some(container) = current {
            if container.scope.id() == scope {
                return Some(container);
            }

            current = container.parent.as_ref();
        }

        None
    }
}
