//! # Upwell
//!
//! A component- and service-oriented framework. Depend on this single crate; it re-exports
//! the layered core — `upwell-core` (vocabulary + resolver), `upwell-di` (the DI
//! engine), `upwell-hooks`, `upwell-dirs`, `upwell-config`, and `upwell-app`
//! (the protocol-agnostic application core) — plus the procedural macros.
//!
//! Protocols (the RPC daemon, HTTP, jobs, ...) live in their own crates, which depend on this
//! one: depend on `upwell` plus the protocol crate you use (`upwell-rpc`, `upwell-axum`,
//! `upwell-jobs`), each in its own repository under <https://github.com/upwell-rs>.

// ---------------------------------------------------------------------------
// Leaf vocabulary + resolver model.
// ---------------------------------------------------------------------------
#[cfg(not(target_family = "wasm"))]
pub use upwell_core::*;

/// Component lifetime scopes: the [`Scope`] trait a protocol's topology is built from,
/// plus the universal marker types. A protocol-scoped component selects a marker from that
/// protocol's module; a `#[component]` defaults to [`Singleton`].
///
/// The core defines only the universal anchors [`Singleton`] and [`Transient`]; a protocol
/// crate defines its own scopes (for example `Connection` and `Request` in `upwell-rpc`).
#[cfg(not(target_family = "wasm"))]
pub mod scope {
    pub use upwell_core::scope::{Root, Singleton, Transient};
}

#[cfg(not(target_family = "wasm"))]
pub mod context;

/// Component condition descriptors, callback inputs, and [`resolve`](condition::resolve),
/// the raw config read a condition callback may make.
#[cfg(not(target_family = "wasm"))]
pub mod condition {
    pub use upwell_config::condition::{ResolvedConfig, resolve};
    pub use upwell_core::condition::*;
}

// ---------------------------------------------------------------------------
// DI engine: descriptors, container, factories, registry.
// ---------------------------------------------------------------------------
#[cfg(not(target_family = "wasm"))]
pub use upwell_di::{
    BoxedComponent, COMPONENTS, Component, ComponentChange, ComponentConstructionContext,
    ComponentContainer, ComponentDescriptor, ComponentFactories, ComponentFactory,
    ComponentFactoryDescriptor, ComponentFactoryRole, ComponentRegistry, ComponentSource,
    ConditionCatalog, ConditionDecision, ConditionDependency, ConditionError, ConditionEvaluation,
    ConditionFactSnapshot, ConditionOutcome, DeclaredScope, Deferred, Dep, DescriptorFor, Dynamic,
    EffectiveGraph, Factory, FactoryIdentity, FactoryOutput, Fresh, FreshFromContainer,
    FromContainer, GenerationSnapshot, HotUpdate, HotUpdateFactory, HotUpdateOutput, Injectable,
    Lazy, Live, LiveCell, LiveRebind, LiveRef, NodeAction, OneShot, PROVIDERS, PlannedNode,
    Previous, Provided, ProviderDescriptor, ProviderOf, ProviderOrder, ProviderOrderDirection,
    ReadyComponentFactory, ReadyFactory, ReasonKind, Registration, RegistryFor, ReplacementFactory,
    RootResolver, ScopeContainer, ScopeRegistry, ScopedConstruction, ServiceComponent,
    SpecImplDescriptor, StaleGraphCandidate, StoredValue, TransitionPlan, TransitionReason,
    UnplannedConstruction, UpwellDescriptor, ValidatedConditionEvaluation, Wired, Wiring,
    dependency_of, dependency_of_observed, dispatch_factory, dispatch_hot_update,
    dispatch_ready_factory, dispatch_replacement, dispatch_transition, erase_provider, factories,
    factory_dependencies, from_boxed, hot_update_dependencies, provider_live_cell,
    replacement_dependencies, topological_sort,
};
/// The descriptor catalog: every catalogued descriptor of a program, whatever its kind.
///
/// [`register!`](catalog::register) adds a descriptor of any kind, including a kind of your own,
/// and [`of`](catalog::of) and [`lookup`](catalog::lookup) read the descriptors of a type.
///
/// The entries that the framework's macros add, for components, factories, hooks and spec
/// implementations, exist only with the `tooling` feature;
/// [`GENERATED`](catalog::GENERATED) says whether this build has them. An entry that
/// [`register!`](catalog::register) adds exists in every build.
/// [`missing_extended_impls`](catalog::missing_extended_impls) reads them to list the spec
/// implementations whose type is not registered for a spec they extend, and
/// [`duplicate_spec_impls`](catalog::duplicate_spec_impls) to list those of one spec that have the
/// same address.
///
/// ```
/// use upwell::{UpwellDescriptor, catalog};
///
/// /// A descriptor kind of this crate.
/// #[derive(Clone, Copy)]
/// struct Owner(&'static str);
///
/// impl UpwellDescriptor for Owner {
///     const KIND: &'static str = "billing/owner";
/// }
///
/// /// The type the owners describe.
/// struct Invoices;
///
/// static BILLING: Owner = Owner("billing");
/// static AUDIT: Owner = Owner("audit");
///
/// upwell::catalog::register!(subject = Invoices, descriptor = &BILLING);
/// upwell::catalog::register!(subject = Invoices, descriptor = &AUDIT);
///
/// # fn main() {
/// assert_eq!(catalog::of::<Invoices>().count(), 2);
/// assert_eq!(catalog::lookup::<Invoices, Owner>().count(), 2);
/// # }
/// ```
#[cfg(not(target_family = "wasm"))]
pub mod catalog {
    #[doc(hidden)]
    pub use upwell_di::catalog::__submit;
    #[doc(inline)]
    pub use upwell_di::catalog::register;
    pub use upwell_di::catalog::{
        CATALOG, Catalog, CatalogEntry, Contributor, DescriptorKind, DuplicateSpecImpl,
        ErasedDescriptor, GENERATED, MissingExtendedImpl, duplicate_spec_impls, entries, lookup,
        missing_extended_impls, of,
    };
}

/// The DI layer's own error/result, exposed under distinct names so macro-generated
/// **factory** code can name them without colliding with another layer's `Error`/`Result`.
#[cfg(not(target_family = "wasm"))]
pub use upwell_di::{Error as DiError, Result as DiResult};

// ---------------------------------------------------------------------------
// Hooks.
// ---------------------------------------------------------------------------
#[cfg(not(target_family = "wasm"))]
pub use upwell_hooks::{
    ComponentHooks, FiredHook, FiredHooks, HookCall, HookDescriptor, HookKind, HookManager,
    HookParam, HookParticipation, HookRole, HookRouting, Shutdown, Startup, no_hooks,
};
/// The hook layer's own error/result, exposed under distinct names so macro-generated hook
/// code can name them without colliding with another layer's `Error`/`Result`.
#[cfg(not(target_family = "wasm"))]
pub use upwell_hooks::{Error as HookError, Result as HookResult};

// ---------------------------------------------------------------------------
// Directories.
// ---------------------------------------------------------------------------
#[cfg(not(target_family = "wasm"))]
pub use upwell_dirs::{Dir, DirKind, DirectoriesManager};

// ---------------------------------------------------------------------------
// Config: Cfg, ConfigManager, reload, the config store, the directory resolver.
// ---------------------------------------------------------------------------
#[cfg(not(target_family = "wasm"))]
pub use upwell_config::schema;
#[cfg(not(target_family = "wasm"))]
pub use upwell_config::{
    BindingFacts, CONFIG_BINDINGS, Cfg, CfgNext, ChangedBinding, ComponentHookReport,
    ConditionFactSource, ConditionFacts, ConfigBinding, ConfigBindingDescriptor, ConfigDefaults,
    ConfigError, ConfigManager, ConfigProperties, ConfigReload, ConfigReloadError, ConfigReloader,
    ConfigStore, ContainerConfigExt, DefaultSpec, DirectoriesResolver, EnumTag, HookOutcome,
    ReloadCause, ReloadProposal, ReloadSummary, ReloadTarget, ReloadTriggers, ReloadableConfig,
    StagedConfig, StagedReload, spawn_reload_triggers, stop_reload_triggers,
};

// ---------------------------------------------------------------------------
// Protocol-agnostic application core (always available): the App/Plugin seam, the runtime
// handle, lifecycle/shutdown, and the opt-in config-property builtins.
// ---------------------------------------------------------------------------
#[cfg(not(target_family = "wasm"))]
pub use upwell_app::Error as AppError;
#[cfg(not(target_family = "wasm"))]
#[doc(hidden)]
pub use upwell_app::HostLifecycleCapabilities;
#[cfg(not(target_family = "wasm"))]
pub use upwell_app::contribute;
#[cfg(not(target_family = "wasm"))]
pub use upwell_app::{
    AnyScopeEnded, App, AppBuilder, AppConditionEvaluation, AppConditionState, AppHost,
    AppRegistry, AppRuntime, AppStage, ApplicationPluginRegistrar, BootstrapContext, Built,
    CandidateGraph, ComponentRetired, ComponentRetirement, ComponentTransitionReport,
    CompositionDiagnostic, CompositionDiagnostics, CompositionDirective, CompositionEdge,
    CompositionPhase, CompositionTarget, ContributionId, ContributionProvenance, Contributor,
    DisplacedGeneration, ENTRIES, EarlyPluginCatalog, EarlyPluginPlan, EffectivePluginPlan,
    EntryDescriptor, EntryError, EntryId, EntryOwner, EntryScope, EntryTable, EntryTargets,
    ExecutionMode, HostError, IdErrorKind, Initial, InstallationOrigin, InstallationProvenance,
    InvalidCompositionId, LifecyclePhase, LogFormat, LoggingConfig, OpenScope, OpenerSeeds,
    Opening, OpensUnder, ParentScope, PendingTransition, PhaseError, PhaseTiming, Plugin,
    PluginContribution, PluginContributionKind, PluginContributions, PluginDeclaration, PluginId,
    PluginPlanError, PluginRelation, PluginResolutionPlan, PluginSlotId, PluginWithOptions,
    PreBuild, PreBuildContext, PreparedApp, PreparedProtocol, PreparedScopeTopology,
    ProtocolDefinition, ProtocolId, ProtocolPluginRegistrar, ProtocolRuntime, RelationKind,
    RelationTarget, ReplacementDecision, ResolvedPlugin, RestartReason, RestartRequired,
    RetirementContext, RetirementReason, RunError, RuntimeReloader, RuntimeTransitionReport,
    RuntimeView, SCOPES, ScopeBoundary, ScopeBuilder, ScopeDeclaration, ScopeEnd, ScopeEndContext,
    ScopeEndKind, ScopeEnded, ScopeEntry, ScopeOpener, ScopeParent, ScopeRun, ScopeTopology,
    ScopeTopologyError, ScopeWork, SeedClaim, SeedClaimError, SeedConsumer, Seeds, Serve,
    ServerConfig, Setup, ShutdownHandle, ShutdownSignal, SlotPolicy, SpanEvents,
    SuppressionDecision, TransitionAborted, TransitionAttemptId, TransitionCommitted,
    TransitionDecision, TransitionFailure, TransitionHookContext, TransitionHookOutcome,
    TransitionHookReport, TransitionOutcome, TransitionOutcomeContext, TransitionPhase,
    TransitionProposal, TransitionRejection, TransitionVerdict, TryScopeWork, ValidationContext,
    build_host, build_host_context, build_prepared_host, extend_late_plugins, prepare_host,
    prepare_host_context, prepare_setup_host_context, rank_below, resolve_early_plugins,
    resolve_host_dependency, resolve_host_plugin_catalog, retain_host_plugin_catalog, serve_host,
    setup_host, setup_host_context,
};

/// Versioned protocol-neutral developer-tooling schema and prepared-state projection types.
#[cfg(all(not(target_family = "wasm"), feature = "tooling"))]
pub mod tooling {
    pub use upwell_app::{
        ToolingContributionError, ToolingContributions, ToolingEndpoint, ToolingProbeOutputError,
        ToolingProbeOutputTargetError, ToolingProbeTargetError, ToolingProjectionError,
        ToolingRelationshipKind,
    };
    pub use upwell_tooling_schema::*;
}

/// Internal contracts named by generated application code.
#[cfg(not(target_family = "wasm"))]
#[doc(hidden)]
pub mod __private {
    #[cfg(feature = "cli")]
    pub mod clap_scope {
        //! Holds only the `clap` name for generated code to glob-import.
        //!
        //! Clap's derives find `clap` through the glob, while an application's own
        //! `use upwell::clap;` still takes precedence over it.

        pub use upwell_app::clap;
    }

    #[cfg(feature = "tooling")]
    pub use upwell_app::tooling::{
        catch_probe_panic, emit_probe_envelope_from_env, install_process_probe_panic_hook,
        probe_host, probe_target_identity_from_env,
    };

    #[cfg(all(feature = "cli", feature = "tooling"))]
    pub use upwell_app::tooling::probe_bootstrapped_host;
}

#[cfg(all(not(target_family = "wasm"), feature = "cli"))]
pub use upwell_app::{
    BootstrapError, BootstrapOptions, BootstrapPolicy, BootstrapState, CliCommand,
    CliDefinitionError, CliDefinitionSource, CliError, CliPhase, ColorChoice, CommandContext,
    CommandContextError, CommandError, ParsedPluginArgs, PluginCliCommand, PluginCliPhase,
    PluginCliProviderKind, PluginCliProviderMetadata, PluginCliRegistrar, PluginCommandContext,
    SelectedPluginCliCommand, bootstrap_application, bootstrap_application_with_policy, clap,
    configure_bootstrap_config, configure_bootstrap_directories, dispatch_cli_command,
    finalize_bootstrap, prepare_cli_context, validate_cli,
};

// The generic `App<P>` / `AppBuilder<P>` and named `app!` definitions are at the root
// (protocol-agnostic core). A protocol's own surface lives in its own crate, so the facade root
// stays free of protocol-specific names.

// ---------------------------------------------------------------------------
// Wire-contract status types and stream item codecs.
// ---------------------------------------------------------------------------
pub use upwell_client::{
    Flags, PredefinedCode, StatusCode, StreamDecode, StreamDecodeError, StreamEncode,
    StreamEncodeError,
};

// ---------------------------------------------------------------------------
// Procedural macros: the core macros (including the protocol-agnostic `app!`) are
// always available; a protocol's own macros live in its crate.
// ---------------------------------------------------------------------------
pub use upwell_macros::{app, component, config, context, entry, injectable, methods, scope, when};

/// Re-exported so macro-generated code can reference the `#[distributed_slice]` attribute
/// through the facade crate without user crates depending on `linkme` directly. The generated
/// registration that names it is server-only (gated out on wasm), so this is too.
#[cfg(not(target_family = "wasm"))]
#[doc(hidden)]
pub use upwell_di::linkme;

/// Re-exported so macro-generated code can reach `inventory::collect!`/`submit!`/`iter` (the
/// alternate registration backend, selected on Mach-O targets) through the facade. Server-only,
/// like the `linkme` re-export.
#[cfg(not(target_family = "wasm"))]
#[doc(hidden)]
pub use upwell_di::inventory;

/// The protocol-agnostic **client** core: the [`Transport`](client::Transport) base and the
/// per-call-shape capability traits ([`Unary`](client::Unary),
/// [`ServerStreaming`](client::ServerStreaming), …) generated clients build on.
/// Always available (like [`app`]-layer items); a protocol (RPC, HTTP, …) implements
/// the capabilities it supports. Generated client code roots here, so it is identical across
/// protocols.
pub mod client {
    pub use upwell_client::*;
}

/// The protocol-neutral service-spec contract: the [`Operation`](spec::Operation) trait, its
/// [`Shape`](spec::Shape), and the descriptors a `#[spec]` trait lowers to.
pub mod spec {
    pub use upwell_spec::*;
}

/// Application directory kinds (`Config`, `Data`, `Cache`, `State`, `Runtime`, `Tmp`), the
/// typed [`Dir`] wrapper, and the [`DirectoriesManager`]. Inject `Dir<dirs::Config>`.
#[cfg(not(target_family = "wasm"))]
pub mod dirs {
    pub use upwell_dirs::*;
}

/// Config source-format markers for `ConfigManager<F>`: [`Toml`](upwell_config::Toml),
/// the format-erased [`Dynamic`](upwell_config::Dynamic), and (with the `yaml` feature)
/// `Yaml`.
#[cfg(not(target_family = "wasm"))]
pub mod config {
    pub use upwell_config::{
        Dynamic, EnvResolver, Format, FormatId, MapResolver, Resolver, ResolverChain, Toml,
    };

    #[cfg(feature = "yaml")]
    pub use upwell_config::Yaml;
}

/// Per-instance scope logs: the `upwell.scope` span, the routing layer and the log stream.
#[cfg(not(target_family = "wasm"))]
pub mod logs {
    #[cfg(feature = "tracing-subscriber")]
    pub use upwell_app::logs::ScopeLogLayer;
    pub use upwell_app::logs::{
        DEFAULT_LOG_BUFFER, InstanceLogs, LogField, LogOptions, LogRecord, SCOPE_LOG_TARGET,
        SCOPE_SPAN_NAME, ScopeLog, ScopeLogSink, ScopeLogStream, ScopeLogs,
    };
}

/// Framework builtins: the seeded [`ShutdownHandle`] and [`RuntimeReloader`] injectables, the opt-in
/// [`ServerConfig`] / [`LoggingConfig`] property structs, and the feature-gated
/// `init_tracing` subscriber helper.
#[cfg(not(target_family = "wasm"))]
pub mod builtins {
    pub use upwell_app::builtins::{LoggingConfig, ServerConfig};

    #[cfg(feature = "tracing-subscriber")]
    pub use upwell_app::builtins::{InitTracingError, init_tracing};
}

/// The common imports for the **core framework**: `use upwell::prelude::*;`. Pair with
/// the protocol crate's own prelude (for example `upwell_rpc::prelude::*`) for the protocol layer.
pub mod prelude {
    // The macros are built for the host and usable from any target (their generated server code is
    // gated out on wasm); the framework *types* are the native-stack surface, compiled out on wasm.
    pub use crate::{app, component, config, context, entry, injectable, methods, scope, when};

    #[cfg(not(target_family = "wasm"))]
    pub use crate::{
        App, Cfg, Component, ConfigManager, ConfigProperties, Deferred, Dep, Dir, DirKind,
        DirectoriesManager, Fresh, FreshFromContainer, Injectable, Lazy, Plugin,
        ProtocolDefinition, ProtocolRuntime, RuntimeDescriptor, Scope, Serve, ServiceComponent,
    };

    #[cfg(all(not(target_family = "wasm"), feature = "cli"))]
    pub use crate::{Built, CliCommand, CommandContext, PreBuild, Setup};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facade_exposes_core_types() {
        let td = TypeDescriptor::of::<u8>("byte");

        assert_eq!(td.name, "byte");
        assert_eq!(td.type_id, type_id_of::<u8>());
    }
}
