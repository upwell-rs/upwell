//! The Upwell protocol-agnostic application core.
//!
//! This crate ties the DI engine, config, hooks, and dirs into a runnable [`App`] that is
//! generic over the [`ProtocolDefinition`] it prepares. It owns the [`AppBuilder`], the agnostic
//! [`AppRegistry`], scope planning, the lifecycle/serve envelope, the [`AppRuntime`] handle
//! a protocol drives requests through, and the protocol state/serve seams.
//!
//! It is *protocol-agnostic*: it knows nothing of RPC, HTTP, or any wire format. A protocol
//! (the native RPC daemon, a future axum binding) is a sibling crate that implements these
//! traits over this foundation.

pub mod app;
pub mod builtins;
pub mod composition;
pub mod entry;
pub mod error;
pub mod host;
pub mod lifecycle;
pub mod logs;
pub mod plugin;
pub mod protocol;
pub mod registry;
pub mod runtime;
pub mod scope;
#[cfg(test)]
mod test_support;
#[cfg(feature = "tooling")]
pub mod tooling;
pub mod transition;

#[doc(hidden)]
pub use app::HostLifecycleCapabilities;
pub use app::{App, AppBuilder, PreparedApp};
pub use builtins::{
    LogFormat, LoggingConfig, ParseLogFormatError, RuntimeReloader, ServerConfig, SpanEvents,
};
pub use composition::{
    CompositionDiagnostic, CompositionDiagnostics, CompositionDirective, CompositionEdge,
    CompositionPhase, CompositionTarget, ContributionId, ContributionProvenance, Contributor,
    EarlyPluginPlan, IdErrorKind, InstallationOrigin, InstallationProvenance, InvalidCompositionId,
    PluginDeclaration, PluginId, PluginRelation, PluginResolutionPlan, PluginSlotId, ProtocolId,
    RelationKind, RelationTarget, ReplacementDecision, ResolvedPlugin, SlotPolicy,
    SuppressionDecision, extend_late_plugins, resolve_early_plugins,
};
pub use entry::{
    ENTRIES, EntryDescriptor, EntryError, EntryId, EntryOwner, EntryTable, EntryTargets,
};
pub use error::{Error, Result};
pub use host::{
    AppHost, AppStage, BootstrapContext, Built, ExecutionMode, HostError, Initial, LifecyclePhase,
    PhaseError, PreBuild, Setup, build_host, build_host_context, build_prepared_host, prepare_host,
    prepare_host_context, prepare_setup_host_context, resolve_host_dependency,
    resolve_host_plugin_catalog, retain_host_plugin_catalog, serve_host, setup_host,
    setup_host_context,
};
#[cfg(feature = "cli")]
pub use host::{
    BootstrapError, BootstrapOptions, BootstrapPolicy, BootstrapState, CliCommand,
    CliDefinitionError, CliDefinitionSource, CliError, CliPhase, ColorChoice, CommandContext,
    CommandContextError, CommandError, ParsedPluginArgs, PluginCliCommand, PluginCliPhase,
    PluginCliProviderKind, PluginCliProviderMetadata, PluginCliRegistrar, PluginCommandContext,
    SelectedPluginCliCommand, bootstrap_application, bootstrap_application_with_policy,
    configure_bootstrap_config, configure_bootstrap_directories, dispatch_cli_command,
    finalize_bootstrap, prepare_cli_context, validate_cli,
};
pub use lifecycle::{ShutdownHandle, ShutdownSignal};
pub use plugin::{
    ApplicationPluginRegistrar, EarlyPluginCatalog, EffectivePluginPlan, Plugin,
    PluginContribution, PluginContributionKind, PluginContributions, PluginPlanError,
    PluginWithOptions, ProtocolPluginRegistrar,
};
pub use protocol::{
    PreBuildContext, PreparedProtocol, ProtocolDefinition, ProtocolRuntime, Serve,
    ValidationContext,
};
pub use registry::{
    APPLICATION_CLAIMANT, AppConditionEvaluation, AppRegistry, OpenerSeeds, SeedClaim,
    SeedClaimError, SeedConsumer,
};
pub use runtime::{
    AnyScopeEnded, AppConditionState, AppRuntime, ComponentRetired, ComponentRetirement,
    ComponentTransitionReport, DisplacedGeneration, EntryScope, HookTarget, OpenScope, Opening,
    OpensUnder, ParentScope, PendingTransition, PhaseTiming, RetirementContext, RetirementReason,
    RunError, RuntimeTransitionReport, RuntimeView, ScopeBuilder, ScopeEnd, ScopeEndContext,
    ScopeEndKind, ScopeEnded, ScopeEntry, ScopeOpener, ScopeRun, ScopeRunTarget, ScopeWork, Seeds,
    TransitionAborted, TransitionAttemptId, TransitionCommitted, TransitionDecision,
    TransitionFailure, TransitionHookContext, TransitionHookOutcome, TransitionHookReport,
    TransitionOutcome, TransitionOutcomeContext, TransitionPhase, TransitionProposal,
    TransitionRejection, TransitionVerdict, TryScopeWork,
};
pub use scope::{
    PreparedScopeTopology, SCOPES, ScopeBoundary, ScopeDeclaration, ScopeParent, ScopeTopology,
    ScopeTopologyError, rank_below,
};
#[cfg(feature = "tooling")]
pub use tooling::{
    ResourceDisplay, ToolingContributionError, ToolingContributions, ToolingEndpoint,
    ToolingProbeOutputError, ToolingProbeOutputTargetError, ToolingProbeTargetError,
    ToolingProjectionError, ToolingRelationshipKind,
};
pub use transition::{CandidateGraph, RestartReason, RestartRequired};
pub use upwell_core::{EntryKey, Scope, ScopeId, ScopeKey, namespaced_id};

#[cfg(feature = "tooling")]
pub use upwell_tooling_schema as tooling_schema;

/// Whether upwell-app's own `tooling` feature is on.
///
/// Exists so protocol crates can check their build-script cfg through [`assert_tooling_cfg`].
#[doc(hidden)]
pub const TOOLING_FEATURE: bool = cfg!(feature = "tooling");

/// Asserts a protocol crate's `upwell_tooling` cfg equals upwell-app's `tooling` feature.
///
/// Call it as `upwell_app::assert_tooling_cfg(cfg!(upwell_tooling))` from an ungated test: it
/// fails, instead of silently dropping the gated tests, when the crate's `build.rs` stops calling
/// `upwell_build::configure_tooling()`.
///
/// # Panics
///
/// Panics when the cfg and the feature differ.
#[doc(hidden)]
#[track_caller]
pub fn assert_tooling_cfg(upwell_tooling: bool) {
    assert_eq!(
        upwell_tooling, TOOLING_FEATURE,
        "`upwell_tooling` cfg differs from upwell-app's `tooling` feature: this crate's build.rs \
         must call `upwell_build::configure_tooling()` and list upwell-app as a direct dependency"
    );
}

#[cfg(feature = "cli")]
pub use clap;
