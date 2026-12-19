//! Protocols whose serving panics, to prove the shutdown hooks still run before the panic resumes.

use upwell::AppError;
use upwell_app::{
    AppRegistry, AppRuntime, PreparedProtocol, ProtocolDefinition, ProtocolRuntime, ScopeTopology,
    Serve, ShutdownSignal, ValidationContext,
};

/// Panics while its serve future is constructed or polled, as [`PanicPhase`] picks.
#[derive(Default)]
pub(crate) struct PanicProtocol;

pub(crate) struct PreparedPanicProtocol;

pub(crate) struct PanicRuntime;

#[derive(Clone, Copy)]
pub(crate) enum PanicPhase {
    Construction,
    Poll,
}

impl ProtocolDefinition for PanicProtocol {
    type Prepared = PreparedPanicProtocol;
    type Error = AppError;

    const ID: upwell_app::ProtocolId =
        upwell::namespaced_id!(upwell_app::ProtocolId, "test/panic-cleanup");
    const SCOPE_TOPOLOGY: ScopeTopology = ScopeTopology::empty();

    fn register(&self, _registry: &mut AppRegistry) {}

    fn prepare(self, _context: &ValidationContext<'_>) -> Result<Self::Prepared, Self::Error> {
        Ok(PreparedPanicProtocol)
    }
}

impl PreparedProtocol for PreparedPanicProtocol {
    type Runtime = PanicRuntime;
    type Error = AppError;

    fn build(self, _runtime: &AppRuntime) -> Result<Self::Runtime, Self::Error> {
        Ok(PanicRuntime)
    }
}

impl ProtocolRuntime for PanicRuntime {
    type Error = AppError;
}

impl Serve<PanicPhase> for PanicRuntime {
    fn serve(
        self,
        _runtime: AppRuntime,
        _shutdown: ShutdownSignal,
        phase: PanicPhase,
    ) -> impl std::future::Future<Output = Result<(), Self::Error>> + Send {
        if matches!(phase, PanicPhase::Construction) {
            panic!("serve future construction panic");
        }

        async move { panic!("serve future polling panic") }
    }
}

#[derive(Default)]
pub(crate) struct PanickingProtocol;

pub(crate) struct PreparedPanickingProtocol;

pub(crate) struct PanickingRuntime;

impl ProtocolDefinition for PanickingProtocol {
    type Prepared = PreparedPanickingProtocol;
    type Error = upwell_app::Error;

    const ID: upwell::ProtocolId = upwell::namespaced_id!(upwell::ProtocolId, "test/panicking");
    const SCOPE_TOPOLOGY: upwell::ScopeTopology = upwell::ScopeTopology::empty();

    fn register(&self, _registry: &mut AppRegistry) {}

    fn prepare(
        self,
        _context: &upwell::ValidationContext<'_>,
    ) -> Result<Self::Prepared, Self::Error> {
        Ok(PreparedPanickingProtocol)
    }
}

impl PreparedProtocol for PreparedPanickingProtocol {
    type Runtime = PanickingRuntime;
    type Error = upwell_app::Error;

    fn build(self, _runtime: &AppRuntime) -> Result<Self::Runtime, Self::Error> {
        Ok(PanickingRuntime)
    }

    #[cfg(feature = "tooling")]
    fn tooling(&self, contributions: &mut upwell_app::ToolingContributions) {
        contributions.display(upwell_app::ResourceDisplay {
            label: Some(String::from("Panicking test protocol")),
            ..Default::default()
        });
    }
}

impl ProtocolRuntime for PanickingRuntime {
    type Error = upwell_app::Error;
}

impl Serve<()> for PanickingRuntime {
    async fn serve(
        self,
        _runtime: AppRuntime,
        _shutdown: ShutdownSignal,
        _endpoint: (),
    ) -> Result<(), Self::Error> {
        panic!("protocol panic")
    }
}
