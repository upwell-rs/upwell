//! Which parent a request opens under, and what a session shares.

use super::*;

#[tokio::test]
async fn requests_open_under_their_session_or_the_connection_in_one_app() {
    let dir = config_dir(1);
    let served = build(with_sessions(dir.path())).await;

    assert_eq!(served.view(Some("ada")).await, "ada@1");
    assert_eq!(served.view(None).await, "root@1");
    assert_eq!(served.view(Some("bob")).await, "bob@1");
    assert_eq!(served.client(Some("ada")).await, "ada");
    assert_eq!(served.client(None).await, "root");
}

#[tokio::test]
async fn a_session_builds_its_components_once_across_its_requests() {
    let dir = config_dir(1);
    let served = build(with_sessions(dir.path())).await;
    let sessions = served.sessions();

    for _ in 0..3 {
        assert_eq!(served.view(Some("cy")).await, "cy@1");
    }

    assert_eq!(served.client(Some("cy")).await, "cy");
    assert_eq!(served.view(Some("dan")).await, "dan@1");

    let client = sessions
        .get("cy")
        .expect("the session is cached")
        .container()
        .get::<SessionClient>()
        .expect("the session holds its client");

    assert_eq!(client.user, "cy");
    assert_eq!(
        CLIENT_BUILDS.load(Ordering::SeqCst),
        2,
        "each session built its client once, whatever its requests injected"
    );
}
