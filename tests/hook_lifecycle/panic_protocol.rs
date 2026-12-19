//! Protocols whose serving panics, to prove the shutdown hooks still run before the panic resumes.

use upwell::AppError;
use upwell_app::{
    AppRegistry, AppRuntime, PreparedProtocol, ProtocolDefinition, ProtocolRuntime, ScopeTopology,
    Serve, ShutdownSignal, ValidationContext,
};

/// Panics while its serve future is constructed or polled, as [`PanicPhase`] picks.
#[derive(Default)]
pub(crate) struct PanicProtocol;

/// The prepared form of [`PanicProtocol`].
pub(crate) struct PreparedPanicProtocol;

/// The runtime of [`PanicProtocol`], whose serve panics.
pub(crate) struct PanicRuntime;

/// Where [`PanicRuntime`] panics.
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
