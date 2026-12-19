//! Reading the head under `deny_unplanned`: filling the seed is not a construction an entry must
//! declare, while building an undeclared component that reads it still fails.

use super::*;

#[tokio::test]
async fn an_undeclared_seed_read_is_allowed_and_an_undeclared_build_is_not() {
    let (server, session) = TestProtocolServer::serve_connected(app().deny_unplanned()).await;
    let mut meta = request(&session, Some(UNDECLARED));
    let mut built_undeclared = request(&session, Some(UNDECLARED));
    let mut built_declared = request(&session, Some(DECLARED));

    let meta = meta.inject::<TestHead>().await;
    let built_undeclared = built_undeclared.inject::<Arc<Reader>>().await;
    let built_declared = built_declared.inject::<Arc<Reader>>().await;

    assert_eq!(
        meta.as_ref().map(tenant_of).ok().flatten().as_deref(),
        Some("original")
    );
    assert!(
        built_undeclared.is_err(),
        "the entry does not declare the reader"
    );
    assert_eq!(
        built_declared
            .expect("the entry declares the reader")
            .tenant
            .as_deref(),
        Some("original")
    );

    server.shutdown([session]).await;
}
