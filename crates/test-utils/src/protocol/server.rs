//! Serving a [`TestApp`] on a task the test owns.

use upwell_app::ShutdownHandle;

use super::definition::{TestApp, TestEndpoint};
use super::driver::{TestDriver, TestSession};
use crate::{AbortOnDropTask, deadline};

/// A [`TestApp`] serving on its own task: startup hooks have run and reload triggers are
/// active, as for any served application.
///
/// Connections it opens belong to the test: [`shutdown`](Self::shutdown) stops serving and
/// runs the shutdown hooks, whatever connections are still open.
pub struct TestProtocolServer {
    driver: TestDriver,
    shutdown: ShutdownHandle,
    task: AbortOnDropTask<upwell_app::Result<()>>,
}

impl TestProtocolServer {
    /// Serves `app` and waits until it serves.
    ///
    /// # Panics
    ///
    /// When serving fails before it starts, such as a failing startup hook, or does not start
    /// within the default test timeout.
    pub async fn start(app: TestApp) -> Self {
        let shutdown = app.shutdown_handle();
        let (endpoint, ready) = TestEndpoint::new();
        let mut task = AbortOnDropTask::spawn("test protocol server", app.serve(endpoint));
        let driver = match deadline("test protocol server start", ready).await {
            Ok(driver) => driver,
            Err(_) => match task.join().await {
                Ok(()) => panic!("test protocol server stopped before serving"),
                Err(error) => panic!("test protocol server failed to start: {error}"),
            },
        };

        Self {
            driver,
            shutdown,
            task,
        }
    }

    /// The driver opening scopes on the served runtime.
    pub fn driver(&self) -> &TestDriver {
        &self.driver
    }

    /// Opens a connection, as [`TestDriver::connect`] does.
    ///
    /// # Panics
    ///
    /// When the connection scope fails to open; open it through [`driver`](Self::driver) to
    /// observe the failure.
    pub async fn connect(&self) -> TestSession {
        deadline("test protocol connect", self.driver.connect())
            .await
            .expect("the test connection opens")
    }

    /// Drops `sessions`, then stops serving and waits for the shutdown hooks.
    ///
    /// # Panics
    ///
    /// When serving fails or does not stop within the default test timeout.
    pub async fn shutdown<I>(mut self, sessions: I)
    where
        I: IntoIterator<Item = TestSession>,
    {
        sessions.into_iter().for_each(drop);
        self.shutdown.shutdown();
        self.task
            .join()
            .await
            .unwrap_or_else(|error| panic!("test protocol server failed: {error}"));
    }
}
