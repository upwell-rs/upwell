//! The context an operation of a spec is called with.

use upwell_app::EntryScope;

use super::super::driver::TestSession;
use super::super::scopes::TestRequest;
use super::super::seeds::TestHead;

/// The call context of the test protocol: one call of a spec's operation, in its own request
/// scope.
pub struct TestSpecCall {
    scope: EntryScope<TestRequest>,
}

impl TestSpecCall {
    /// A call that runs in `scope`.
    pub fn new(scope: EntryScope<TestRequest>) -> Self {
        Self { scope }
    }

    /// Opens a request scope with an empty head on `session`, for one call.
    ///
    /// # Errors
    ///
    /// When an eager component of the request scope fails to build.
    pub async fn open(session: &TestSession) -> upwell_app::Result<Self> {
        let opened = session
            .requests()
            .builder(TestRequest)
            .under(session.scope())
            .seed(TestHead::new())
            .open_on_demand()
            .await?;

        Ok(Self::new(EntryScope::from_container(
            opened.into_container(),
        )))
    }

    /// The request scope the call runs in.
    pub fn scope(&self) -> &EntryScope<TestRequest> {
        &self.scope
    }
}
