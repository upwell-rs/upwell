//! Component factory descriptors: one construction recipe each, and the merged `Registration`
//! element that carries factories and hooks.

use std::{fmt, future::Future, pin::Pin};

use upwell_core::{DependencyDescriptor, ScopeKey, UpwellDescriptor};
use upwell_hooks::HookDescriptor;

use super::{BoxedComponent, Component, ComponentConstructionContext};

/// Async factory function pointer for constructing a component.
pub type ComponentFactory =
    for<'a> fn(
        &'a mut ComponentConstructionContext,
    ) -> Pin<Box<dyn Future<Output = crate::Result<BoxedComponent>> + Send + 'a>>;

/// Synchronous factory function pointer that builds a component without allocating a
/// future when every dependency is ready to read.
///
/// `Ok(None)` means a dependency needs construction or dynamic selection, so the caller
/// runs the [`ComponentFactory`] instead. A ready factory only reads, so giving up
/// part-way has no effect the async run could observe.
pub type ReadyComponentFactory =
    fn(&ComponentConstructionContext) -> crate::Result<Option<BoxedComponent>>;

/// How the container uses one of a component's construction recipes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentFactoryRole {
    /// The field-injection default, used only when no explicit factory exists.
    Default,
    /// An `#[init]` or `factory = path` constructor, preferred over the default.
    Explicit,
    /// A static state-aware replacement, used only when a runtime transition replaces an
    /// active instance. It reads the previous instance through
    /// [`Previous`](crate::Previous) and may resolve only dependencies the effective
    /// ordinary factory also declares.
    Replacement,
    /// A transition handler: receives the planned change for its component and selects
    /// a one-shot factory for that transition, or declines so the declared strategy
    /// applies. It declares no dependencies of its own.
    Transition,
    /// An explicit hot-update preparation, used only when a runtime transition keeps the
    /// active instance and updates it in place. It reads the instance through
    /// [`Previous`](crate::Previous) and may resolve only dependencies the effective
    /// ordinary factory also declares.
    HotUpdate,
}

impl fmt::Display for ComponentFactoryRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let role = match self {
            Self::Default => "default",
            Self::Explicit => "explicit",
            Self::Replacement => "replacement",
            Self::Transition => "transition handler",
            Self::HotUpdate => "hot-update",
        };

        f.write_str(role)
    }
}

/// One way to construct a component, carrying the dependencies *that constructor*
/// needs (zero or many).
///
/// A component owns a slice of these (its `{Type}Factories` distributed slice): the
/// `#[component]`/`#[service]` field-injection [`Default`](ComponentFactoryRole::Default)
/// plus any [`Explicit`](ComponentFactoryRole::Explicit) factories contributed by an
/// `#[init]` or `factory = path`, and at most one
/// [`Replacement`](ComponentFactoryRole::Replacement). The effective ordinary one is chosen
/// by [`ComponentDescriptor::effective_factory`](super::ComponentDescriptor::effective_factory).
#[derive(Clone, Copy)]
pub struct ComponentFactoryDescriptor {
    /// Stable identity of this construction recipe within its owning component.
    ///
    /// This identity is part of graph transition comparison. Change it whenever the recipe's
    /// construction semantics change. IDs must be non-empty and unique within a component.
    pub id: &'static str,
    pub construct: ComponentFactory,
    /// The synchronous path tried before [`construct`](Self::construct), when the
    /// factory has one.
    pub construct_ready: Option<ReadyComponentFactory>,
    /// The factory's dependency edges, reported at runtime. Read only at build.
    pub dependencies: fn() -> Vec<DependencyDescriptor>,
    pub role: ComponentFactoryRole,
    /// The scopes this recipe builds its instance in, one placement each. Empty inherits
    /// every scope the component declares, so a single-scope component never states it.
    /// Explicit recipes with distinct scopes, or one recipe listing several, place one
    /// component type in several scopes (see [`ComponentDescriptor::placements`](super::ComponentDescriptor::placements)); the
    /// scopes of one type may not share a hierarchy.
    pub scopes: &'static [ScopeKey],
}

impl ComponentFactoryDescriptor {
    /// Builds the component through [`construct_ready`](Self::construct_ready) when every
    /// dependency is ready, and through [`construct`](Self::construct) otherwise.
    pub(crate) async fn build(
        &self,
        cx: &mut ComponentConstructionContext,
    ) -> crate::Result<BoxedComponent> {
        if let Some(construct_ready) = self.construct_ready
            && let Some(built) = construct_ready(cx)?
        {
            return Ok(built);
        }

        (self.construct)(cx).await
    }
}

impl fmt::Debug for ComponentFactoryDescriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComponentFactoryDescriptor")
            .field("id", &self.id)
            .field("dependencies", &(self.dependencies)())
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

impl UpwellDescriptor for ComponentFactoryDescriptor {
    const KIND: &'static str = "factory";
}

/// The merged element type of a component's single `{Type}Registrations` `linkme` slice.
///
/// Folding factories and hooks into one element type lets the base `#[component]` declare **one**
/// distributed slice — hence one linker section — instead of two. The `inventory` backend does
/// not use this: there, factories and hooks stay in separate `DescriptorFor` buckets (extra
/// collections cost no sections), so this enum is a linkme-path-only concern.
#[derive(Clone, Copy)]
pub enum Registration {
    Factory(ComponentFactoryDescriptor),
    Hook(HookDescriptor),
}

impl Registration {
    /// Wraps a factory.
    pub const fn factory(descriptor: ComponentFactoryDescriptor) -> Self {
        Self::Factory(descriptor)
    }

    /// Wraps a hook.
    pub const fn hook(descriptor: HookDescriptor) -> Self {
        Self::Hook(descriptor)
    }

    /// The factory, if this entry is one.
    pub fn as_factory(&self) -> Option<&ComponentFactoryDescriptor> {
        match self {
            Self::Factory(factory) => Some(factory),

            Self::Hook(_) => None,
        }
    }

    /// The hook, if this entry is one.
    pub fn as_hook(&self) -> Option<&HookDescriptor> {
        match self {
            Self::Hook(hook) => Some(hook),

            Self::Factory(_) => None,
        }
    }
}

impl UpwellDescriptor for Registration {
    const KIND: &'static str = "registration";
}

/// A component type's own construction factories.
///
/// Implemented for each `#[component]`/`#[service]` by the macro to return that
/// type's `{Type}Factories` distributed slice.
pub trait ComponentFactories {
    /// Every factory contributed to this component type.
    fn factories() -> &'static [ComponentFactoryDescriptor];
}

/// The scope marker a `#[component]` declares, named at the type level.
///
/// Implemented by `#[component]` and `#[service]`, so the transition recipes an impl-block
/// macro declares (`#[replace]`, `#[transition]`, `#[hot_update]`) are checked against
/// the singleton scope at compile time. A hand-written component declares its recipes with
/// [`factories!`](crate::factories) instead, and registry validation checks the scope.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{Self}` declares transition recipes but is not a `#[component]`",
    note = "declare the recipes of a hand-written component with `factories!`"
)]
pub trait DeclaredScope: Component {
    /// The scope marker type from `#[component(scope = ..)]`, `Singleton` when omitted.
    type Scope;
}
