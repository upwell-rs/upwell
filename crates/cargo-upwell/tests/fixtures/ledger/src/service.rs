//! Homeledger's transaction service and its injected runtime dependencies.

use std::sync::Arc;

use crate::audit::AuditSink;
use crate::components::{DatabaseConfig, DatabaseConnection, LedgerConfig};
use crate::operations::OperationsRegistry;
use crate::protocol::AuditPolicyConfig;
use upwell::{Cfg, Dep, ServerConfig, component, methods};

/// The transaction service demonstrates config, provider, plugin, and framework injection.
#[component(scope = upwell_test_utils::protocol::TestRequest)]
pub struct LedgerService {
    /// A config value bound at `homeledger.ledger`, injected by property path as `Cfg<T>`.
    #[config("homeledger.ledger")]
    config: Cfg<LedgerConfig>,
    /// The same `DatabaseConfig` type bound at two paths, selected here by path, proving
    /// configs key on the path rather than the type.
    #[config("homeledger.database.reader")]
    reader: Cfg<DatabaseConfig>,
    #[config("homeledger.database.writer")]
    writer: Cfg<DatabaseConfig>,
    /// Every configured audit sink.
    audit_sinks: Vec<Arc<dyn AuditSink>>,
    /// Runtime marker contributed by the statically installed operations plugin.
    operations: Arc<OperationsRegistry>,
    /// Audit policy supplied by the selected protocol-default replacement plugin.
    #[config("homeledger.audit")]
    audit_policy: Cfg<AuditPolicyConfig>,
    /// The framework [`ServerConfig`] builtin, bound explicitly at `homeledger.server`.
    #[config("homeledger.server")]
    server: Cfg<ServerConfig>,
    /// The request's database connection.
    database: Dep<DatabaseConnection>,
}

#[methods]
impl LedgerService {
    /// Records a household transaction and describes it with the configuration it ran under.
    #[allow(dead_code)]
    pub fn record_transaction(&self) -> String {
        let transaction_id = self.database.get().record_transaction();
        let config = self.config.snapshot();
        let reader = self.reader.snapshot();
        let writer = self.writer.snapshot();
        let server = self.server.snapshot();
        let audit_policy = self.audit_policy.snapshot();
        let mut audited_by: Vec<&str> = self
            .audit_sinks
            .iter()
            .map(|sink| sink.destination())
            .collect();

        audited_by.sort_unstable();

        format!(
            "{transaction_id} {} {} {audited_by:?} {}/{} {}d {} {}:{} {} {}",
            config.household,
            config.currency,
            reader.pool_size,
            writer.pool_size,
            audit_policy.retention_days,
            audit_policy.require_review_ticket,
            server.bind,
            server.port,
            std::sync::Arc::strong_count(&self.operations),
            reader.url,
        )
    }
}
