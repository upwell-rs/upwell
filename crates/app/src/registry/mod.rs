use std::any::TypeId;
use std::fmt;
use std::fmt::Write;

use upwell_config::{CONFIG_BINDINGS, ConditionFactSource, ConfigBinding};
use upwell_core::DependencyDescriptor;
use upwell_di::{
    COMPONENTS, Component, ComponentDescriptor, ComponentRegistry, PROVIDERS, ProviderDescriptor,
    ProviderSelectionModel, UnplannedConstruction,
};

use crate::entry::{ENTRIES, EntryDescriptor};
use crate::scope::{PreparedScopeTopology, SCOPES, ScopeDeclaration};

mod condition;
mod config;
mod seeds;

pub use condition::AppConditionEvaluation;
pub(crate) use config::{BoundConfigs, ConfigFault};
pub use seeds::{APPLICATION_CLAIMANT, OpenerSeeds, SeedClaim, SeedClaimError, SeedConsumer};

/// Holds the *agnostic* component, provider, config-binding and entry descriptors of an
/// app — declarations only. Runtime instances live in the
/// [`ScopeContainer`](upwell_di::ScopeContainer).
///
/// Wraps the DI engine's [`ComponentRegistry`] (component/provider graph) with the config
/// bindings and entries, and runs the cross-cutting validation the component graph alone
/// cannot (config edges, entry targets). Protocols keep their own declarations (services,
/// routes) and register only protocol-neutral [`EntryDescriptor`]s here, so this stays
/// usable by any protocol.
#[derive(Clone, Default, Debug)]
pub struct AppRegistry {
    pub components: Vec<ComponentDescriptor>,
    pub providers: Vec<ProviderDescriptor>,
    /// Config bindings (a config type bound to a property path). Populated from the
    /// auto-discovered config bindings slice and from explicit builder bindings.
    pub config_bindings: Vec<ConfigBinding>,
    /// Registered condition-fact sources (a config type's condition facts at one binding
    /// path). Populated from explicit builder registrations.
    pub condition_facts: Vec<ConditionFactSource>,
    /// Entry points, from protocols, plugins and explicit builder registrations.
    pub entries: Vec<EntryDescriptor>,
    /// Scopes the application declares beside its protocol's topology, from `#[scope]`
    /// discovery and explicit builder registrations.
    pub scopes: Vec<ScopeDeclaration>,
    /// Whether a scope opened for an entry may build, on demand, what the entry does not
    /// declare.
    pub unplanned: UnplannedConstruction,
    /// Which values protocols, endpoints and the application guarantee to seed into which
    /// scopes; added with [`claim_seed`](Self::claim_seed).
    pub seed_claims: Vec<SeedClaim>,
    /// The openers of scopes several openers share, each with the seeds it fills; added with
    /// [`declare_opener`](Self::declare_opener).
    pub scope_openers: Vec<OpenerSeeds>,
}

impl AppRegistry {
    /// Collects every link-time-registered agnostic descriptor (components, providers,
    /// config bindings, `#[entry]` functions) into an `AppRegistry`. Protocol variant slices
    /// (e.g. RPC services) are folded in by the protocol definition, not here.
    pub fn collect() -> Self {
        let mut components: Vec<_> = COMPONENTS.iter().copied().collect();
        let mut providers: Vec<_> = PROVIDERS.iter().copied().collect();
        let mut config_bindings: Vec<_> = CONFIG_BINDINGS.iter().map(|d| d.to_binding()).collect();
        let mut entries: Vec<_> = ENTRIES.iter().copied().collect();
        let mut scopes: Vec<_> = SCOPES.iter().copied().collect();

        // Distributed-slice order differs between linkers. Sort auto-discovered
        // descriptors only; explicit builder registrations retain caller order.
        components.sort_by_key(|component| component.id);
        providers.sort_by(|left, right| {
            (left.trait_ty.type_name)()
                .cmp((right.trait_ty.type_name)())
                .then_with(|| (left.concrete_ty.type_name)().cmp((right.concrete_ty.type_name)()))
                .then_with(|| left.qualifier.cmp(right.qualifier))
        });
        config_bindings.sort_by(|left, right| {
            (left.ty.type_name)()
                .cmp((right.ty.type_name)())
                .then_with(|| left.path.cmp(&right.path))
        });
        entries.sort_by_key(|entry| entry.key);
        scopes.sort_by_key(|scope| scope.boundary.id());

        Self {
            components,
            providers,
            config_bindings,
            condition_facts: Vec::new(),
            entries,
            scopes,
            unplanned: UnplannedConstruction::default(),
            seed_claims: Vec::new(),
            scope_openers: Vec::new(),
        }
    }

    /// Registers a declared scope unless the same declaration is already registered, so an
    /// explicit registration and discovery of one `#[scope]` keep it once. Two different
    /// declarations sharing a scope identity are both kept and rejected by preparation.
    pub fn add_scope(&mut self, scope: ScopeDeclaration) {
        let registered = scope.source.is_some()
            && self.scopes.iter().any(|existing| {
                existing.boundary.id() == scope.boundary.id() && existing.source == scope.source
            });

        if !registered {
            self.scopes.push(scope);
        }
    }

    /// Registers the parameter slot of every declared scope that stores its value.
    pub(crate) fn lower_scope_params(&mut self) {
        let params = self.scopes.iter().filter_map(|scope| scope.params);

        self.components.extend(params);
    }

    /// Registers an entry unless the same declaration is already registered under the same
    /// key, so an explicit registration and discovery of one `#[entry]` keep it once. Two
    /// different entries sharing a key are both kept and rejected by preparation.
    pub fn add_entry(&mut self, entry: EntryDescriptor) {
        let registered = entry.source.is_some()
            && self
                .entries
                .iter()
                .any(|existing| existing.key == entry.key && existing.source == entry.source);

        if !registered {
            self.entries.push(entry);
        }
    }

    /// Registers a provider mapping unless the same mapping (trait, concrete type, and
    /// qualifier) is already registered, so an explicit registration and discovery of the
    /// same component do not duplicate it.
    pub fn add_provider(&mut self, provider: ProviderDescriptor) {
        let registered = self.providers.iter().any(|existing| {
            existing.trait_ty.type_id == provider.trait_ty.type_id
                && existing.concrete_ty.type_id == provider.concrete_ty.type_id
                && existing.qualifier == provider.qualifier
        });

        if !registered {
            self.providers.push(provider);
        }
    }

    /// The DI engine's view of this registry — the component/provider graph.
    pub(crate) fn component_registry(&self) -> ComponentRegistry {
        ComponentRegistry {
            components: self.components.clone(),
            providers: self.providers.clone(),
        }
    }

    /// Collapses the registered descriptors to one per type (delegated to the DI engine).
    pub fn resolved_components(&self) -> crate::Result<Vec<ComponentDescriptor>> {
        Ok(self.component_registry().resolved_components()?)
    }

    /// Returns the effective descriptor registered for component type `T`.
    ///
    /// Duplicate registrations are resolved by the same rules used during registry validation.
    pub fn resolved_component<T: Component>(&self) -> crate::Result<Option<ComponentDescriptor>> {
        let type_id = TypeId::of::<T>();
        let component = self
            .resolved_components()?
            .into_iter()
            .find(|component| component.ty.type_id == type_id);

        Ok(component)
    }

    /// Validates structural consistency: the component graph (via the DI engine), then the
    /// config-binding rules.
    pub fn validate(&self) -> crate::Result<()> {
        self.component_registry().validate()?;

        let components = self.resolved_components()?;

        self.validate_configs(&components)?;

        Ok(())
    }

    /// Validates the component graph against a prepared protocol-owned scope topology,
    /// then applies the application configuration-binding rules.
    pub fn validate_with_scope_topology(
        &self,
        topology: &PreparedScopeTopology,
    ) -> crate::Result<()> {
        self.component_registry().validate_with_scope_reachability(
            |consumer, dependency| topology.is_reachable(&consumer, &dependency),
            |ancestor, descendant| topology.encloses(&ancestor, &descendant),
        )?;

        let components = self.resolved_components()?;

        self.component_registry()
            .validate_placement_overlap(&components, |outer, inner| {
                topology.encloses(&outer, &inner)
            })?;

        let selection = self
            .component_registry()
            .provider_selection_model(&components)?;

        self.validate_seed_claims(&components, &selection, topology)?;
        self.validate_configs(&components)?;

        Ok(())
    }

    pub(crate) fn validate_effective_with_scope_topology(
        &self,
        components: &[ComponentDescriptor],
        selection: &ProviderSelectionModel,
        topology: &PreparedScopeTopology,
    ) -> crate::Result<()> {
        self.component_registry()
            .validate_with_scope_reachability_using(
                components,
                selection,
                |consumer, dependency| topology.is_reachable(&consumer, &dependency),
                |ancestor, descendant| topology.encloses(&ancestor, &descendant),
            )?;
        self.component_registry()
            .validate_placement_overlap(components, |outer, inner| {
                topology.encloses(&outer, &inner)
            })?;
        self.validate_seed_claims(components, selection, topology)?;
        self.validate_configs(components)?;

        Ok(())
    }

    fn write_components(&self, f: &mut impl Write) -> fmt::Result {
        let components = self
            .resolved_components()
            .unwrap_or_else(|_| self.components.clone());

        writeln!(f, "Components:")?;
        for c in &components {
            writeln!(f, "  {}", c.name)?;

            let deps = c.dependencies();

            if !deps.is_empty() {
                Self::write_dependency(f, deps.iter())?
            }
        }

        Ok(())
    }

    fn write_dependency<'a>(
        f: &mut impl Write,
        deps: impl Iterator<Item = &'a DependencyDescriptor>,
    ) -> fmt::Result {
        write!(f, "    depends on:")?;
        for (i, dep) in deps.enumerate() {
            if i > 0 {
                write!(f, ",")?;
            }

            write!(f, " {}", dep.name)?;
        }

        writeln!(f)?;

        Ok(())
    }
}

impl fmt::Display for AppRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_components(f)
    }
}

#[cfg(test)]
mod tests;
