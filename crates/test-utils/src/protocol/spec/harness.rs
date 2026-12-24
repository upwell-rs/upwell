//! The setup of a test that calls the operations of a spec.

use upwell_app::AppBuilder;

use super::call::TestSpecCall;
use crate::TestEnvironment;
use crate::protocol::{TestApp, TestProtocol, TestProtocolServer, TestSession};

/// Serves a fresh test application named `name` and runs `check` with one connection to it.
///
/// The application has every component of the test program, and its startup hooks have run. It and
/// its environment live until `check` returns.
///
/// # Panics
///
/// When the application does not build, start or stop, or the connection does not open.
pub async fn with_session<F>(name: &str, check: F)
where
    F: AsyncFnOnce(TestSession),
{
    with_registered_session(name, AppBuilder::auto_discover, check).await;
}

/// [`with_session`] for an application that has what `register` adds to it, in place of every
/// component of the test program.
pub(super) async fn with_registered_session<F>(
    name: &str,
    register: impl FnOnce(AppBuilder<TestProtocol>) -> AppBuilder<TestProtocol>,
    check: F,
) where
    F: AsyncFnOnce(TestSession),
{
    let environment = TestEnvironment::new(&format!("upwell-{name}-"));
    let builder = TestApp::builder(name)
        .config_source(environment.config())
        .directories(environment.directories());
    let (server, session) = TestProtocolServer::serve_connected(register(builder)).await;

    check(session).await;
    server.shutdown([]).await;
}

/// Opens a call on a connection of a fresh test application, as [`with_session`] does, and runs
/// `check` with it.
///
/// # Panics
///
/// As [`with_session`], and when the call's scope does not open.
pub async fn with_call<F>(name: &str, check: F)
where
    F: AsyncFnOnce(TestSpecCall),
{
    with_session(name, async |session| {
        let call = TestSpecCall::open(&session)
            .await
            .expect("the call's scope opens");

        check(call).await;
    })
    .await;
}
