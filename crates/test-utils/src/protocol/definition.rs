//! The protocol definition, its prepared and built states, and the endpoint it serves.

use tokio::sync::oneshot;
use upwell_app::{
    App, AppRegistry, AppRuntime, PreparedProtocol, ProtocolDefinition, ProtocolId,
    ProtocolRuntime, ScopeTopology, Serve, ShutdownSignal, ValidationContext,
};

use super::driver::TestDriver;
use super::scopes::SCOPE_TOPOLOGY;
use super::seeds::{HEAD_DESCRIPTOR, PEER_DESCRIPTOR};

/// An application served by the test protocol.
pub type TestApp = App<TestProtocol>;

/// A protocol for tests of the core: it opens [`TestConnection`](super::TestConnection) and
/// [`TestRequest`](super::TestRequest) scopes and runs work in them, with no wire format.
///
/// It registers the seed slots of [`TestPeer`](super::TestPeer) and
/// [`TestHead`](super::TestHead) and nothing else; the application registers its components,
/// entries and seed claims as with any protocol.
#[derive(Default)]
pub struct TestProtocol;

/// The test protocol, validated.
pub struct PreparedTestProtocol;

/// The test protocol, built. Serving it hands a [`TestDriver`] to the [`TestEndpoint`]'s owner
/// and waits for shutdown.
pub struct TestRuntime;

/// Where a serving [`TestRuntime`] sends its driver.
pub struct TestEndpoint {
    ready: oneshot::Sender<TestDriver>,
}

impl TestEndpoint {
    /// An endpoint and the receiver its driver arrives on once serving starts, after the
    /// startup hooks ran.
    pub fn new() -> (Self, oneshot::Receiver<TestDriver>) {
        let (ready, driver) = oneshot::channel();

        (Self { ready }, driver)
    }
}

impl ProtocolDefinition for TestProtocol {
    type Prepared = PreparedTestProtocol;
    type Error = upwell_app::Error;

    const ID: ProtocolId = upwell_core::namespaced_id!(ProtocolId, "upwell-test/protocol");
    const SCOPE_TOPOLOGY: ScopeTopology = SCOPE_TOPOLOGY;

    fn register(&self, registry: &mut AppRegistry) {
        registry.components.push(PEER_DESCRIPTOR);
        registry.components.push(HEAD_DESCRIPTOR);
    }

    fn prepare(self, _context: &ValidationContext<'_>) -> upwell_app::Result<Self::Prepared> {
        Ok(PreparedTestProtocol)
    }
}

impl PreparedProtocol for PreparedTestProtocol {
    type Runtime = TestRuntime;
    type Error = upwell_app::Error;

    fn build(self, _runtime: &AppRuntime) -> upwell_app::Result<Self::Runtime> {
        Ok(TestRuntime)
    }
}

impl ProtocolRuntime for TestRuntime {
    type Error = upwell_app::Error;
}

impl Serve<TestEndpoint> for TestRuntime {
    async fn serve(
        self,
        runtime: AppRuntime,
        mut shutdown: ShutdownSignal,
        endpoint: TestEndpoint,
    ) -> upwell_app::Result<()> {
        let driver = TestDriver::new(&runtime)?;

        // The receiver may be gone already; serving then just waits for shutdown.
        let _ = endpoint.ready.send(driver);

        shutdown.wait().await;

        Ok(())
    }
}
