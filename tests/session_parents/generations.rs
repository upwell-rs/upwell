//! What a request under a session sees of the session's runtime generation: eager components,
//! accessors and singletons, before and after a reload.

use super::*;

/// The user of the session the reader finds through the invocation context, or `outside`.
async fn read_scoped(served: &Served, user: Option<&str>) -> String {
    served
        .try_run(user, |reader: Arc<SessionReader>| async move {
            ok(match reader.client.get().await {
                Ok(client) => client.user.clone(),
                Err(_) => String::from("outside"),
            })
        })
        .await
        .expect("the request runs")
}

#[tokio::test]
async fn eager_request_components_and_scoped_accessors_see_the_session() {
    let dir = config_dir(1);
    let served = build(
        with_sessions(dir.path())
            .component::<EagerProbe>()
            .component::<SessionReader>(),
    )
    .await;

    assert_eq!(read_scoped(&served, Some("dee")).await, "dee");
    assert_eq!(
        EAGER_SAW
            .lock()
            .expect("the probe lock is healthy")
            .as_deref(),
        Some("dee"),
        "the eager opening ran under the session"
    );
    assert_eq!(read_scoped(&served, None).await, "outside");
    assert_eq!(
        EAGER_SAW
            .lock()
            .expect("the probe lock is healthy")
            .as_deref(),
        Some("root")
    );
}

#[tokio::test]
async fn a_session_keeps_its_generation_after_a_reload() {
    let dir = config_dir(1);
    let served = build(with_sessions(dir.path())).await;
    let runtime = &served.runtime;
    let sessions = served.sessions();

    assert_eq!(served.view(Some("eve")).await, "eve@1");

    write_value(dir.path(), 2);

    let report = runtime.reload_config().await.expect("reload succeeds");

    assert!(
        report.is_committed(),
        "a changed value commits a generation"
    );

    let session = sessions.get("eve").expect("the session is cached");

    assert_eq!(
        runtime.generations_behind(session.container()),
        Some(1),
        "the session reports how far behind it is"
    );
    assert_eq!(
        served.view(Some("eve")).await,
        "eve@1",
        "a request under the session runs on the session's generation"
    );
    assert_eq!(
        served.view(None).await,
        "root@2",
        "a request under the root runs on the current generation"
    );
    assert_eq!(
        served.view(Some("fay")).await,
        "fay@2",
        "a session opened after the reload runs on the current generation"
    );
}

/// Builds the session's watcher and reports whether it kept one.
async fn warm(served: &Served, user: &str) -> String {
    served
        .try_run(
            Some(user),
            |watcher: Option<Arc<SessionWatcher>>| async move {
                ok(match watcher.and_then(|watcher| watcher.watcher.clone()) {
                    Some(_) => String::from("watching"),
                    None => String::from("unwatched"),
                })
            },
        )
        .await
        .expect("the request runs")
}

/// Reads through the session's watcher without injecting anything request-scoped, so only an
/// opening at once lets its accessor find the request scope.
async fn read_through_watcher(served: &Served, user: &str) -> String {
    let session = served.sessions().session(user).await;

    served
        .try_run(Some(user), || async move {
            let watcher = session
                .container()
                .get::<SessionWatcher>()
                .and_then(|session| session.watcher.clone())
                .expect("the session kept its watcher");

            ok(match watcher.value.get().await {
                Ok(value) => value.label.clone(),
                Err(error) => format!("failed: {error}"),
            })
        })
        .await
        .expect("the request runs")
}

#[tokio::test]
async fn an_old_session_opens_its_requests_at_once_while_its_generation_has_an_accessor() {
    let dir = config_dir(1);
    let served = build(
        with_sessions(dir.path())
            .component::<RequestValue>()
            .component::<Watcher>()
            .component::<SessionWatcher>(),
    )
    .await;

    assert_eq!(warm(&served, "ivy").await, "watching");
    assert_eq!(read_through_watcher(&served, "ivy").await, "request value");

    write_config(dir.path(), 1, Gate::Closed);

    let report = served
        .runtime
        .reload_config()
        .await
        .expect("reload succeeds");

    assert!(
        report.is_committed(),
        "closing the gate commits a generation"
    );
    assert_eq!(
        warm(&served, "jo").await,
        "unwatched",
        "the current generation has no watcher"
    );
    assert_eq!(
        read_through_watcher(&served, "ivy").await,
        "request value",
        "the old session's generation still reads the request scope, so it opens at once"
    );
}
