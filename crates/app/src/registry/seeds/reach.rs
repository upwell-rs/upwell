//! What reaches each component placement, so a requirement is checked only against the openers
//! that can open an instance for it, and in the scopes a transient component is built in.

use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::iter;

use upwell_core::{
    DependencyDescriptor, EntryKey, ResolutionMode, Scope, ScopeId, ScopeKey, Singleton,
};
use upwell_di::{ComponentDescriptor, ProviderDescriptor, ProviderSelectionModel};

use super::OpenerSeeds;
use crate::entry::EntryDescriptor;
use crate::scope::{PreparedScopeTopology, ScopeBoundary};

/// What reaches one component placement: the entries whose targets lead to it, and the
/// openers whose roots, such as global middleware, do.
#[derive(Default)]
pub(super) struct ComponentReach<'a> {
    pub(super) entries: HashSet<&'a EntryKey>,
    pub(super) openers: HashSet<&'a str>,
}

/// What reaches each component placement, the placements every opening of their scope may
/// build (the eager components and what they depend on), and the scopes each component is built
/// in. Every walk follows dependency edges, and the trait providers each edge selects by its
/// qualifier and cardinality, to the placement a consumer's scope resolves, never to a
/// placement of the same type in an unrelated scope.
pub(super) struct EntryReach<'a> {
    components: HashMap<Placement, ComponentReach<'a>>,
    every_opening: HashSet<Placement>,
    built_in: HashMap<&'static str, HashSet<ScopeId>>,
}

/// One component built in one scope: a scoped component in its own scope, a transient one in
/// the scope of the consumer requesting it. Reach is kept per placement, so a transient that
/// every opening of one scope builds is not assumed built by every opening of another scope
/// that requests it too.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Placement {
    id: &'static str,
    scope: ScopeId,
}

impl<'a> EntryReach<'a> {
    /// Walks from every entry's targets, every opener's roots and every eager component, and
    /// finds the scopes every transient component is resolved from.
    pub(super) fn of(
        components: &[ComponentDescriptor],
        providers: &[ProviderDescriptor],
        selection: &ProviderSelectionModel,
        entries: &'a [EntryDescriptor],
        openers: &'a [OpenerSeeds],
        topology: &PreparedScopeTopology,
    ) -> Self {
        let graph = Graph::of(components, providers, selection, topology);
        let mut reach = Self {
            components: HashMap::new(),
            every_opening: HashSet::new(),
            built_in: HashMap::new(),
        };
        let eager_roots = components
            .iter()
            .filter(|component| component.construction.is_eager())
            .flat_map(|component| graph.every(component.ty.type_id, component.scope));

        reach.every_opening = reach.record(graph.walk(eager_roots));

        for entry in entries {
            let targets = (entry.targets)()
                .iter()
                .flat_map(|target| graph.edge(target, entry.scope, entry.scope))
                .collect::<Vec<_>>();

            for placement in reach.record(graph.walk(targets)) {
                reach
                    .components
                    .entry(placement)
                    .or_default()
                    .entries
                    .insert(&entry.key);
            }
        }

        for opener in openers {
            let roots = opener
                .roots
                .iter()
                .flat_map(|root| graph.every(root.type_id, opener.scope));

            for placement in reach.record(graph.walk(roots)) {
                reach
                    .components
                    .entry(placement)
                    .or_default()
                    .openers
                    .insert(opener.opener.as_str());
            }
        }

        reach.record(graph.transient_consumers(components));

        reach
    }

    /// What reaches `component` built in `scope`, or `None` when every opener of that scope
    /// must be assumed to reach it: an eager component and everything it depends on are built
    /// on every opening of the scope they are built in, and a placement nothing reaches may
    /// still be resolved by any instance.
    pub(super) fn of_placement(
        &self,
        component: &ComponentDescriptor,
        scope: ScopeId,
    ) -> Option<&ComponentReach<'a>> {
        let placement = Placement {
            id: component.id,
            scope,
        };

        if self.every_opening.contains(&placement) {
            return None;
        }

        self.components.get(&placement)
    }

    /// The scopes the transient `component` is resolved from, or `None` when no consumer of
    /// it is known.
    pub(super) fn transient_scopes(
        &self,
        component: &ComponentDescriptor,
    ) -> Option<&HashSet<ScopeId>> {
        self.built_in.get(component.id)
    }

    /// Records the scope each placement of `walk` is built in, and hands the walk back.
    fn record(&mut self, walk: HashSet<Placement>) -> HashSet<Placement> {
        for placement in &walk {
            self.built_in
                .entry(placement.id)
                .or_default()
                .insert(placement.scope);
        }

        walk
    }
}

/// The components by type, the concrete types providing each trait, the provider selection
/// that decides which of them an edge resolves, the topology that decides which placement a
/// consumer's scope resolves, and the scopes a `Current` edge may read from during an
/// invocation of each scope.
struct Graph<'c> {
    by_type: HashMap<TypeId, Vec<&'c ComponentDescriptor>>,
    providers: HashMap<TypeId, Vec<TypeId>>,
    selection: &'c ProviderSelectionModel,
    topology: &'c PreparedScopeTopology,
    readable: HashMap<ScopeId, Vec<ScopeKey>>,
}

/// One type to resolve from `consumer`, during an invocation of the scope a `Current` edge
/// resolves from: the scope of the component that depends on it, or, over a `Current` edge,
/// the invocation or a scope enclosing it.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Step {
    ty: TypeId,
    consumer: ScopeKey,
    invocation: ScopeKey,
}

impl<'c> Graph<'c> {
    fn of(
        components: &'c [ComponentDescriptor],
        providers: &[ProviderDescriptor],
        selection: &'c ProviderSelectionModel,
        topology: &'c PreparedScopeTopology,
    ) -> Self {
        let mut by_type: HashMap<TypeId, Vec<&ComponentDescriptor>> = HashMap::new();
        let mut provided: HashMap<TypeId, Vec<TypeId>> = HashMap::new();

        for component in components {
            by_type
                .entry(component.ty.type_id)
                .or_default()
                .push(component);
        }

        for provider in providers {
            provided
                .entry(provider.trait_ty.type_id)
                .or_default()
                .push(provider.concrete_ty.type_id);
        }

        Self {
            by_type,
            providers: provided,
            selection,
            topology,
            readable: readable_scopes(topology),
        }
    }

    /// Every component placement the `roots` steps reach over dependency edges and the trait
    /// providers each edge selects, the roots' own placements included. An edge reaches only
    /// the placements its consumer's scope resolves, and builds a transient one in that scope;
    /// a `Current` edge resolves from the roots' scope, the invocation the walk starts in, and
    /// from every scope enclosing it.
    fn walk(&self, roots: impl IntoIterator<Item = Step>) -> HashSet<Placement> {
        let mut pending: Vec<Step> = roots.into_iter().collect();
        let mut seen: HashSet<Step> = HashSet::new();
        let mut walk = HashSet::new();

        while let Some(step) = pending.pop() {
            if !seen.insert(step) {
                continue;
            }

            for component in self.resolved(step.ty, step.consumer.id()) {
                let scope = match component.scope.is_transient() {
                    true => step.consumer,
                    false => component.scope,
                };

                walk.insert(Placement {
                    id: component.id,
                    scope: scope.id(),
                });

                for dependency in component.dependencies() {
                    pending.extend(self.edge(&dependency, scope, step.invocation));
                }
            }
        }

        walk
    }

    /// The steps `dependency` takes from a consumer in `consumer`, during an invocation of
    /// `invocation`: to its own type unless it is qualified, since a qualified edge selects only
    /// providers, and to each trait provider it selects by its qualifier and cardinality, as
    /// runtime resolution selects them. A dynamic edge, whose providers are registered at
    /// runtime, may reach every provider of its trait.
    ///
    /// A `Current` edge resolves from the invocation, and is kept conservative: its descriptor
    /// is also the one a `Scoped<S, T>` accessor reports, which resolves from the invocation
    /// chain's instance of `S` without naming `S`. It therefore takes the steps it would take
    /// from `invocation` and from every scope enclosing it on any chain, the root included, so
    /// a provider closer to the invocation never hides one an accessor reads farther out.
    fn edge(
        &self,
        dependency: &DependencyDescriptor,
        consumer: ScopeKey,
        invocation: ScopeKey,
    ) -> Vec<Step> {
        if dependency.resolution != ResolutionMode::Current {
            return self.selected(dependency, consumer, invocation);
        }

        let only_invocation = [invocation];
        let readable = self
            .readable
            .get(&invocation.id())
            .map_or(&only_invocation[..], Vec::as_slice);

        readable
            .iter()
            .flat_map(|scope| self.selected(dependency, *scope, invocation))
            .collect()
    }

    /// The steps `dependency` takes when resolved from `consumer`: to its own type unless it is
    /// qualified, and to each trait provider selection picks from there.
    fn selected(
        &self,
        dependency: &DependencyDescriptor,
        consumer: ScopeKey,
        invocation: ScopeKey,
    ) -> Vec<Step> {
        let ty = dependency.ty.type_id;
        let selected: Vec<TypeId> = match dependency.dynamic {
            true => self.every_provider(ty).collect(),
            false => self
                .selection
                .selected_providers_with_scope_reachability(dependency, consumer, |from, to| {
                    self.topology.is_reachable(&from, &to)
                })
                .iter()
                .map(|provider| provider.concrete_ty.type_id)
                .collect(),
        };

        dependency
            .qualifier
            .is_none()
            .then_some(ty)
            .into_iter()
            .chain(selected)
            .map(|ty| Step {
                ty,
                consumer,
                invocation,
            })
            .collect()
    }

    /// The steps a root of type `ty` resolved in `scope` takes when no edge says which provider
    /// it selects: to the type itself and to every provider of it.
    fn every(&self, ty: TypeId, scope: ScopeKey) -> impl Iterator<Item = Step> + '_ {
        iter::once(ty)
            .chain(self.every_provider(ty))
            .map(move |ty| Step {
                ty,
                consumer: scope,
                invocation: scope,
            })
    }

    fn every_provider(&self, ty: TypeId) -> impl Iterator<Item = TypeId> + '_ {
        self.providers.get(&ty).into_iter().flatten().copied()
    }

    /// The placements the dependencies of every scoped component reach where one of them, or a
    /// provider it selects, has a transient placement, so every transient component is built in
    /// the scopes of the components that depend on it, directly or through other transient
    /// components.
    fn transient_consumers(&self, components: &[ComponentDescriptor]) -> HashSet<Placement> {
        let roots = components
            .iter()
            .filter(|component| !component.scope.is_transient())
            .flat_map(|component| {
                component
                    .dependencies()
                    .iter()
                    .flat_map(|dependency| self.edge(dependency, component.scope, component.scope))
                    .collect::<Vec<_>>()
            })
            .filter(|step| self.has_transient_placement(step.ty));

        self.walk(roots)
    }

    fn has_transient_placement(&self, ty: TypeId) -> bool {
        self.by_type.get(&ty).is_some_and(|placements| {
            placements
                .iter()
                .any(|placement| placement.scope.is_transient())
        })
    }

    /// The placements of `ty` a consumer in `consumer` resolves: its own scope's or an
    /// enclosing one's, or a transient one, built where it is requested.
    fn resolved(
        &self,
        ty: TypeId,
        consumer: ScopeId,
    ) -> impl Iterator<Item = &'c ComponentDescriptor> + '_ {
        self.by_type
            .get(&ty)
            .into_iter()
            .flatten()
            .copied()
            .filter(move |component| {
                component.scope.is_transient()
                    || self.topology.is_reachable(&consumer, &component.scope.id())
            })
    }
}

/// The scopes a `Current` edge may read from during an invocation of each boundary: the
/// boundary itself, every boundary enclosing it on any chain, and the root.
fn readable_scopes(topology: &PreparedScopeTopology) -> HashMap<ScopeId, Vec<ScopeKey>> {
    let boundaries = topology.boundaries();

    boundaries
        .iter()
        .map(|invocation| {
            let enclosing = boundaries
                .iter()
                .filter(|boundary| topology.encloses(&boundary.id(), &invocation.id()))
                .map(ScopeBoundary::scope);
            let readable = iter::once(invocation.scope())
                .chain(enclosing)
                .chain(iter::once(Singleton::KEY))
                .collect();

            (invocation.id(), readable)
        })
        .collect()
}
