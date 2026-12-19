//! Homeledger's test protocol composition and audit-policy defaults.

use serde::Deserialize;
use upwell::{
    AppRegistry, AppRuntime, ContributionId, Plugin, PluginCliRegistrar, PluginContributions,
    PluginId, PluginSlotId, PreparedProtocol, ProtocolDefinition, ProtocolPluginRegistrar,
    ValidationContext, config, namespaced_id,
};
use upwell_test_utils::protocol::{PreparedTestProtocol, TestProtocol, TestRuntime};

/// Replaceable protocol slot for Homeledger's effective audit policy.
pub const AUDIT_POLICY_SLOT: PluginSlotId = namespaced_id!(PluginSlotId, "homeledger/audit-policy");

/// Optional protocol slot for exporting audit records outside Homeledger.
pub const AUDIT_EXPORT_SLOT: PluginSlotId = namespaced_id!(PluginSlotId, "homeledger/audit-export");

/// Audit requirements injected into the transaction service.
#[config]
#[derive(Deserialize)]
pub struct AuditPolicyConfig {
    pub retention_days: u16,
    pub require_review_ticket: bool,
}

/// Optional external audit-export settings supplied by the protocol default.
#[config]
#[derive(Deserialize)]
pub struct AuditExportConfig {
    #[serde(rename = "destination")]
    pub _destination: String,
}

/// Global compliance context contributed by the selected audit-policy plugin.
#[derive(clap::Args)]
pub struct ComplianceAuditArgs {
    /// Review ticket attached to compliance-sensitive Homeledger operations.
    #[arg(long, global = true, default_value = "local-review")]
    pub(crate) audit_review_ticket: String,
}

/// Homeledger's household-oriented default audit policy.
#[derive(Default)]
pub struct HouseholdAuditPolicyPlugin;

impl Plugin for HouseholdAuditPolicyPlugin {
    const ID: PluginId = namespaced_id!(PluginId, "homeledger/audit-policy-household");

    fn contribute(self, contributions: &mut PluginContributions) {
        contributions.config::<AuditPolicyConfig>(
            namespaced_id!(ContributionId, "homeledger/audit-policy-config"),
            "homeledger.audit",
        );
    }
}

/// Compliance audit policy selected by the shipped Homeledger application.
#[derive(Default)]
pub struct ComplianceAuditPolicyPlugin;

impl Plugin for ComplianceAuditPolicyPlugin {
    const ID: PluginId = namespaced_id!(PluginId, "homeledger/audit-policy-compliance");

    fn contribute(self, contributions: &mut PluginContributions) {
        contributions.config::<AuditPolicyConfig>(
            namespaced_id!(ContributionId, "homeledger/audit-policy-config"),
            "homeledger.audit",
        );
    }

    fn cli(&self, cli: &mut PluginCliRegistrar) {
        cli.args::<ComplianceAuditArgs>(namespaced_id!(
            ContributionId,
            "homeledger/compliance-audit-args"
        ));
    }
}

/// Optional external audit exporter enabled by the protocol unless an application suppresses it.
#[derive(Default)]
pub struct AuditExportPlugin;

impl Plugin for AuditExportPlugin {
    const ID: PluginId = namespaced_id!(PluginId, "homeledger/audit-export");

    fn contribute(self, contributions: &mut PluginContributions) {
        contributions.config::<AuditExportConfig>(
            namespaced_id!(ContributionId, "homeledger/audit-export-config"),
            "homeledger.audit_export",
        );
    }
}

/// The test protocol with Homeledger-owned audit extension slots.
#[derive(Default)]
pub struct HomeledgerProtocol {
    inner: TestProtocol,
}

impl ProtocolDefinition for HomeledgerProtocol {
    type Prepared = PreparedHomeledgerProtocol;
    type Error = upwell::AppError;

    const ID: upwell::ProtocolId = namespaced_id!(upwell::ProtocolId, "homeledger/ledger");
    const SCOPE_TOPOLOGY: upwell::ScopeTopology = TestProtocol::SCOPE_TOPOLOGY;

    fn register(&self, registry: &mut AppRegistry) {
        self.inner.register(registry);
    }

    fn prepare(self, context: &ValidationContext<'_>) -> Result<Self::Prepared, Self::Error> {
        Ok(PreparedHomeledgerProtocol {
            inner: self.inner.prepare(context)?,
        })
    }

    fn register_plugins(plugins: &mut ProtocolPluginRegistrar) {
        TestProtocol::register_plugins(plugins);
        plugins.replaceable_default(AUDIT_POLICY_SLOT, HouseholdAuditPolicyPlugin);
        plugins.optional_default(AUDIT_EXPORT_SLOT, AuditExportPlugin);
    }
}

/// Prepared Homeledger protocol retaining the prepared test protocol.
pub struct PreparedHomeledgerProtocol {
    inner: PreparedTestProtocol,
}

impl PreparedProtocol for PreparedHomeledgerProtocol {
    type Runtime = TestRuntime;
    type Error = upwell::AppError;

    fn build(self, runtime: &AppRuntime) -> Result<Self::Runtime, Self::Error> {
        self.inner.build(runtime)
    }

    fn tooling(&self, contributions: &mut upwell::tooling::ToolingContributions) {
        self.inner.tooling(contributions);
    }
}
