//! The setup of a test that calls the operations of a spec.

use super::call::TestSpecCall;
use crate::TestEnvironment;
use crate::protocol::{TestApp, TestDriver};

/// Builds a fresh test application named `name`, opens a call on one of its connections and runs
/// `check` with it. The application and its environment live until `check` returns.
///
/// # Panics
///
/// When the application does not build, or the connection or the call's scope does not open.
pub async fn with_call<F>(name: &str, check: F)
where
    F: AsyncFnOnce(TestSpecCall),
{
    let environment = TestEnvironment::new(&format!("upwell-{name}-"));
    let app = TestApp::builder(name)
        .config_source(environment.config())
        .directories(environment.directories())
        .build()
        .await
        .expect("the app builds");
    let driver = TestDriver::new(app.runtime()).expect("the test scopes are declared");
    let session = driver.connect().await.expect("a connection opens");
    let call = TestSpecCall::open(&session)
        .await
        .expect("the call's scope opens");

    check(call).await;
}
