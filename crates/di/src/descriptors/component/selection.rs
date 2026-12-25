//! Which factory of a component the container uses for each purpose, and the checks that its
//! factories fit together.

use upwell_core::{DependencyDescriptor, Scope, ScopeKey, Singleton};

use super::{ComponentDescriptor, ComponentFactoryDescriptor, ComponentFactoryRole};

impl ComponentDescriptor {
    /// The factory the container should use for this descriptor's scope: an explicit one if
    /// present (the default is its fallback), or `None` for a manually-provided instance
    /// (no ordinary factory). Errors if more than one explicit factory builds in the
    /// descriptor's scope. Replacement factories never take part in this choice.
    ///
    /// A component with explicit factories in several scopes is expanded into one
    /// descriptor per scope first ([`placements`](Self::placements)), so each placement
    /// sees only the factories that build in its own scope.
    pub fn effective_factory(&self) -> crate::Result<Option<&'static ComponentFactoryDescriptor>> {
        let mut explicit = self
            .factories_with(ComponentFactoryRole::Explicit)
            .filter(|factory| self.factory_scopes(factory).contains(&self.scope));
        let first = explicit.next();

        if first.is_some() && explicit.next().is_some() {
            return Err(crate::Error::AmbiguousFactory(self.name.to_string()));
        }

        match first {
            Some(factory) => Ok(Some(factory)),

            None if self.has_explicit_factory() => Ok(None),

            None => Ok(self.factories_with(ComponentFactoryRole::Default).next()),
        }
    }

    /// The scopes `factory` builds in: its own, or every scope this component declares.
    pub(crate) fn factory_scopes<'a>(
        &'a self,
        factory: &'static ComponentFactoryDescriptor,
    ) -> &'a [ScopeKey] {
        match factory.scopes {
            [] => self.declared_scopes(),
            scopes => scopes,
        }
    }

    /// Every scope this component declares: its [`scopes`](Self::scopes) list, or its one
    /// declared scope. A placement reports the declaration of the component it came from.
    pub fn declared_scopes(&self) -> &[ScopeKey] {
        match (self.scopes, &self.declared_scope) {
            ([], Some(declared)) => std::slice::from_ref(declared),
            ([], None) => std::slice::from_ref(&self.scope),
            (scopes, _) => scopes,
        }
    }

    /// Whether any explicit factory exists, whatever scope it builds in.
    pub(crate) fn has_explicit_factory(&self) -> bool {
        self.factories_with(ComponentFactoryRole::Explicit)
            .next()
            .is_some()
    }

    /// The static state-aware replacement factory, if the component declares one.
    /// Errors if it declares more than one.
    pub fn replacement_factory(
        &self,
    ) -> crate::Result<Option<&'static ComponentFactoryDescriptor>> {
        self.transition_role(ComponentFactoryRole::Replacement)
    }

    /// The transition handler, if the component declares one. Errors if it declares
    /// more than one.
    pub fn transition_handler(&self) -> crate::Result<Option<&'static ComponentFactoryDescriptor>> {
        self.transition_role(ComponentFactoryRole::Transition)
    }

    /// The hot-update preparation, if the component declares one. Errors if it declares
    /// more than one.
    pub fn hot_update_factory(&self) -> crate::Result<Option<&'static ComponentFactoryDescriptor>> {
        self.transition_role(ComponentFactoryRole::HotUpdate)
    }

    /// The single recipe a component declares for a transition-only `role`.
    fn transition_role(
        &self,
        role: ComponentFactoryRole,
    ) -> crate::Result<Option<&'static ComponentFactoryDescriptor>> {
        let mut recipes = self.factories_with(role);
        let first = recipes.next();

        if first.is_some() && recipes.next().is_some() {
            return Err(crate::Error::AmbiguousTransitionFactory {
                component: self.name.to_string(),
                role,
            });
        }

        Ok(first)
    }

    pub(crate) fn factories_with(
        &self,
        role: ComponentFactoryRole,
    ) -> impl Iterator<Item = &'static ComponentFactoryDescriptor> {
        (self.factories)()
            .iter()
            .filter(move |factory| factory.role == role)
    }

    /// Validates factory identities and the transition-recipe contract: a replacement,
    /// transition handler or hot update needs an ordinary factory, and a replacement or
    /// hot update may resolve only dependencies that factory declares, so the planned
    /// construction order stays authoritative for it.
    pub(crate) fn validate_factories(&self) -> crate::Result<()> {
        let mut ids = std::collections::HashSet::new();

        for factory in (self.factories)() {
            if factory.id.is_empty() {
                return Err(crate::Error::EmptyFactoryId(self.name.to_string()));
            }

            if !ids.insert(factory.id) {
                return Err(crate::Error::DuplicateFactoryId {
                    component: self.name.to_string(),
                    factory: factory.id.to_string(),
                });
            }
        }

        let recipes = [
            self.replacement_factory()?,
            self.transition_handler()?,
            self.hot_update_factory()?,
        ];

        for recipe in recipes.into_iter().flatten() {
            self.validate_transition_recipe(recipe)?;
        }

        Ok(())
    }

    fn validate_transition_recipe(&self, recipe: &ComponentFactoryDescriptor) -> crate::Result<()> {
        if self.scope.id() != Singleton::ID {
            return Err(crate::Error::TransitionRecipeOutOfScope {
                component: self.name.to_string(),
                role: recipe.role,
                scope: self.scope.name(),
            });
        }

        let Some(ordinary) = self.effective_factory()? else {
            return Err(crate::Error::TransitionRecipeWithoutFactory {
                component: self.name.to_string(),
                role: recipe.role,
            });
        };

        self.require_declared(
            &(ordinary.dependencies)(),
            &(recipe.dependencies)(),
            recipe.role,
        )
    }

    /// Requires every edge in `requested` to be covered by an edge of the ordinary
    /// factory's `declared` dependencies.
    pub(crate) fn require_declared(
        &self,
        declared: &[DependencyDescriptor],
        requested: &[DependencyDescriptor],
        role: ComponentFactoryRole,
    ) -> crate::Result<()> {
        let undeclared = requested
            .iter()
            .find(|dependency| !declared.iter().any(|edge| stands_in_for(edge, dependency)));

        match undeclared {
            Some(dependency) => Err(crate::Error::UndeclaredTransitionDependency {
                component: self.name.to_string(),
                role,
                dependency: dependency.name.to_string(),
            }),

            None => Ok(()),
        }
    }
}

/// Whether the replacement edge `replacement` is covered by the ordinary edge `ordinary`
/// in the planned graph, so the replacement demands nothing the planner did not schedule.
///
/// The target (`ty`, `qualifier`, `cardinality`, `config`), the `resolution` mode and the
/// `dynamic` validation exemption must match. A replacement may treat a required edge as
/// optional, never the reverse. `name` is display-only and `observation` is ignored: a
/// replacement may read a `Dep<T>` edge as a fixed `Arc<T>` or the reverse.
fn stands_in_for(ordinary: &DependencyDescriptor, replacement: &DependencyDescriptor) -> bool {
    ordinary.ty.type_id == replacement.ty.type_id
        && ordinary.qualifier == replacement.qualifier
        && ordinary.cardinality == replacement.cardinality
        && ordinary.config == replacement.config
        && ordinary.resolution == replacement.resolution
        && ordinary.dynamic == replacement.dynamic
        && (replacement.optional || !ordinary.optional)
}
