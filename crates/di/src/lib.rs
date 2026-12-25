//! The Upwell dependency-injection engine.
//!
//! This crate owns the runtime DI machinery: the parent-linked [`ScopeContainer`], the
//! construction-time [`Factory`]/[`FromContainer`] extractors, the component and provider
//! descriptors, and the [`ComponentRegistry`] that validates the graph. It builds on the
//! leaf vocabulary in `upwell-core` (type descriptors, the dependency model, the
//! resolver abstraction) and on `upwell-hooks` for the per-component hook slice each
//! [`ComponentDescriptor`] carries.
//!
//! Config is deliberately *not* here: it is an external resolver (`upwell-config`)
//! reached through the [`ResolverCtx`](upwell_core::ResolverCtx), so the container
//! stays unaware of it.

pub mod condition;
pub mod construct;
pub mod container;
pub mod context;
pub mod descriptors;
pub mod error;
pub mod layout;
mod observability;
mod primitives;
pub mod registry;
pub mod root;
mod seeded;
#[cfg(test)]
mod test_support;
pub mod transition;

pub use condition::{
    AvailabilityEdge, ConditionCatalog, ConditionDecision, ConditionDependency, ConditionError,
    ConditionEvaluation, ConditionFactSnapshot, ConditionOutcome, ValidatedConditionEvaluation,
};
pub use construct::{
    ComponentChange, Factory, FactoryOutput, FromContainer, HotUpdate, HotUpdateCommit,
    HotUpdateFactory, HotUpdateOutput, OneShot, Previous, ReadyFactory, ReplacementFactory,
    dependency_of, dependency_of_observed, dispatch_factory, dispatch_hot_update,
    dispatch_ready_factory, dispatch_replacement, dispatch_transition, factory_dependencies,
    hot_update_dependencies, replacement_dependencies, short_name,
};
pub use container::{
    ComponentContainer, ComponentSource, ScopeContainer, ScopeRegistry, topological_sort,
};
pub use context::{Current, Scoped, ScopedError};
pub use descriptors::catalog;
pub use descriptors::component::from_boxed;
pub use descriptors::{
    BoxedComponent, COMPONENTS, Cardinality, Component, ComponentConstructionContext,
    ComponentDescriptor, ComponentFactories, ComponentFactory, ComponentFactoryDescriptor,
    ComponentFactoryRole, ConditionDescriptor, DeclaredScope, Dep, DependencyDescriptor,
    DependencyObservation, DescriptorFor, Dynamic, GenerationSnapshot, Injectable, Live, LiveCell,
    LiveRebind, LiveRef, PROVIDERS, Provided, ProviderDescriptor, ProviderMappingId, ProviderOf,
    ProviderOrder, ProviderOrderDirection, ReadyComponentFactory, Registration, RegistryFor,
    ResolutionMode, Scope, ScopeId, ScopeKey, ScopedConstruction, ServiceComponent, Singleton,
    SpecImplDescriptor, StoredValue, Transient, TypeDescriptor, UpwellDescriptor, Wired, Wiring,
    erase_provider, provider_live_cell,
};
pub use error::{
    AmbiguousEnclosingPlacement, ConstructionCycle, DeclaredScopeMismatch,
    DeferredTransientDependency, Error, InvalidFreshDependency, ProviderComponentMissing,
    ProviderOrderCycle, ProviderOrderSourceTraitMismatch, ProviderOrderTargetTraitMismatch,
    RepeatedScope, Result, ScopeUnreachableDependency, ScopeUnreachableProvider, ScopeViolation,
};
pub use layout::{EntryPlan, SlotLayout, UnplannedConstruction};
pub use primitives::{Deferred, Fresh, FreshFromContainer, Lazy};
pub use registry::{
    ComponentRegistry, DependencyConsumer, DependencyFault, DependencySelectionReason,
    DependencySelectionStage, DependencyTarget, ProviderSelectionModel, SelectedDependency,
};
pub use root::{ROOT_RESOLVER_ID, ROOT_RESOLVER_NAME, RootResolver, root_resolver_descriptor};
pub use transition::{
    BindingTransition, DependencyDemand, DependencyDemandId, EffectiveGraph, EffectiveNode,
    EffectiveNodeRole, EffectiveTarget, FactoryIdentity, GraphDiff, NodeAction, NodeChange,
    NodeChangeKind, PlannedNode, ReasonKind, StaleGraphCandidate, TransitionPlan, TransitionReason,
};

/// Re-exported so [`catalog::register!`] can record its call site through a stable path.
#[doc(hidden)]
pub use upwell_core::DescriptorSource;

/// Re-exported so macro-generated code can reach the `#[distributed_slice]` attribute
/// through a stable path.
#[doc(hidden)]
pub use linkme;

/// Re-exported so macro-generated code can reach `inventory::collect!`/`submit!`/`iter`
/// through a stable path — the `inventory` registration backend, selected on macOS or the
/// `upwell_hybrid` cfg.
#[doc(hidden)]
pub use inventory;
