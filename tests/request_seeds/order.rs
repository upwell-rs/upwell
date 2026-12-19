//! Which head a reader sees when steps rewrite it around the scope's opening.
//!
//! A read the entry declares sees the head as it was when the scope opened. A read it does not
//! declare captures the head the first time it happens, so it sees rewrites made after the
//! opening. Before #347 every reader saw the head at the opening.

use super::*;

#[tokio::test]
async fn a_rewrite_before_the_scope_opens_is_seen() {
    let (server, session) = TestProtocolServer::serve_connected(app()).await;
    let mut call = request(&session, Some(DECLARED));

    rewrite(&mut call);

    assert_eq!(read_reader(&mut call).await.as_deref(), Some("rewritten"));

    drop(call);
    server.shutdown([session]).await;
}

#[tokio::test]
async fn a_declared_read_sees_the_head_from_when_the_scope_opened() {
    let (server, session) = TestProtocolServer::serve_connected(app()).await;
    let mut injected = request(&session, Some(DECLARED));
    let mut handled = request(&session, Some(DECLARED));

    open_unrelated(&mut injected).await;
    rewrite(&mut injected);
    open_handle(&mut handled).await;
    rewrite(&mut handled);

    assert_eq!(
        read_reader(&mut injected).await.as_deref(),
        Some("original"),
        "opened by an injection"
    );
    assert_eq!(
        read_reader(&mut handled).await.as_deref(),
        Some("original"),
        "opened by a handle"
    );

    drop((injected, handled));
    server.shutdown([session]).await;
}

#[tokio::test]
async fn an_undeclared_read_sees_the_head_from_when_it_first_reads() {
    let (server, session) = TestProtocolServer::serve_connected(app()).await;
    let mut call = request(&session, Some(UNDECLARED));

    open_unrelated(&mut call).await;
    rewrite(&mut call);

    assert_eq!(
        read_reader(&mut call).await.as_deref(),
        Some("rewritten"),
        "the entry's opening did not read the head, so the first read captured it"
    );

    drop(call);
    server.shutdown([session]).await;
}

#[tokio::test]
async fn a_handle_captures_the_head_when_it_is_handed_out() {
    let (server, session) = TestProtocolServer::serve_connected(app()).await;
    let mut call = request(&session, Some(UNDECLARED));

    open_handle(&mut call).await;
    rewrite(&mut call);

    assert_eq!(read_reader(&mut call).await.as_deref(), Some("original"));

    drop(call);
    server.shutdown([session]).await;
}

#[tokio::test]
async fn a_request_without_an_entry_builds_the_whole_scope_from_its_head() {
    let (server, session) = TestProtocolServer::serve_connected(app()).await;
    let mut call = request(&session, None);

    rewrite(&mut call);

    assert_eq!(read_reader(&mut call).await.as_deref(), Some("rewritten"));

    drop(call);
    server.shutdown([session]).await;
}
