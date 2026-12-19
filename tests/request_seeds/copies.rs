//! Whether a request copies its head into its scope.
//!
//! [`TestCall::captures`] counts the copies, read after the steps before it.

use super::*;

/// A request injecting only [`Reader`].
const READER: EntryKey = namespaced_id!(EntryKey, "test/seeds.reader");

/// A request taking only a handle to its scope.
const HANDLE: EntryKey = namespaced_id!(EntryKey, "test/seeds.handle");

#[tokio::test]
async fn only_a_request_reading_the_seed_copies_the_head() {
    let (server, session) = TestProtocolServer::serve_connected(
        app()
            .scope_entry::<TestRequest, (Arc<Reader>,)>(READER)
            .scope_entry::<TestRequest, ()>(HANDLE),
    )
    .await;
    let mut unrelated = request(&session, Some(UNDECLARED));
    let mut reader = request(&session, Some(READER));
    let mut handle = request(&session, Some(HANDLE));

    open_unrelated(&mut unrelated).await;
    read_reader(&mut reader).await;
    open_handle(&mut handle).await;

    assert_eq!(unrelated.captures(), 0, "no read, no copy");
    assert_eq!(reader.captures(), 1);
    assert_eq!(
        handle.captures(),
        1,
        "a handle may read anything later, so handing it out copies"
    );

    drop((unrelated, reader, handle));
    server.shutdown([session]).await;
}
