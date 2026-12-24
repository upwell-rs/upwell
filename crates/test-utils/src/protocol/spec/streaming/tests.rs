use std::sync::Arc;

use upwell_client::TransportError;

use super::super::dispatch::TestDispatchError;
use super::super::harness::with_session;
use super::*;

/// A transport with the replies 1 and 2 queued.
fn answering() -> TestTransport {
    let transport = TestTransport::new();

    transport.reply(1_u32);
    transport.reply(2_u32);

    transport
}

/// Calls for a stream of responses, which are read to their end.
async fn responses(transport: &TestTransport) -> Result<Vec<u32>, ClientError<(), String>> {
    transport
        .server_stream("Ledger.watch", 3_u32)
        .await?
        .all()
        .await
}

/// The oldest call of `transport`, whose request is an `R`.
fn sent<R: 'static>(transport: &TestTransport) -> (String, R) {
    let (path, request) = transport.take_sent().expect("the call was sent");

    (path, request.take().expect("the request has this type"))
}

#[tokio::test]
async fn the_replies_queued_so_far_are_the_responses() {
    let transport = answering();
    let answered = responses(&transport).await;
    let afterwards = responses(&transport).await;

    assert_eq!(answered.expect("the replies fit"), [1, 2]);
    assert!(afterwards.expect("an empty stream fits").is_empty());
    assert_eq!(sent(&transport), ("Ledger.watch".to_owned(), 3_u32));
}

#[tokio::test]
async fn a_reply_of_another_type_is_an_error_in_the_stream() {
    let transport = answering();

    transport.reply("three");

    let answered = responses(&transport).await;

    assert!(matches!(answered, Err(ClientError::Decode(_))));
}

#[tokio::test]
async fn streamed_requests_are_kept_together_and_take_one_reply() {
    let transport = answering();
    let answered: Result<u32, ClientError<(), String>> = transport
        .client_stream("Ledger.upload", streamed([3_u8, 4]))
        .await;

    assert_eq!(answered.expect("a reply is queued"), 1);
    assert_eq!(
        sent(&transport),
        ("Ledger.upload".to_owned(), vec![3_u8, 4])
    );
    assert_eq!(transport.queued_replies().len(), 1);
}

#[tokio::test]
async fn streamed_requests_without_a_reply_are_kept() {
    let transport = TestTransport::new();
    let unanswered: Result<u32, ClientError<(), String>> = transport
        .client_stream("Ledger.upload", streamed([3_u8]))
        .await;

    assert!(matches!(unanswered, Err(ClientError::ConnectionClosed)));
    assert_eq!(sent(&transport), ("Ledger.upload".to_owned(), vec![3_u8]));
}

#[tokio::test]
async fn both_directions_are_streamed() {
    let transport = answering();
    let answered: TestResponses<u32, String> = transport
        .bidi_stream("Ledger.exchange", streamed([3_u8, 4]))
        .await
        .expect("the call is made");

    assert_eq!(answered.all().await.expect("the replies fit"), [1, 2]);
    assert_eq!(
        sent(&transport),
        ("Ledger.exchange".to_owned(), vec![3_u8, 4])
    );
}

/// Asserts that a call to `path` failed since no implementation is called with a stream.
fn assert_refused<T>(answered: Result<T, ClientError<(), String>>, path: &str) {
    let Err(ClientError::Transport(TransportError::Other(source))) = answered else {
        panic!("the call is refused");
    };

    assert!(matches!(
        source.downcast_ref::<TestDispatchError>(),
        Some(TestDispatchError::Streaming(at)) if at == path
    ));
}

#[tokio::test]
async fn an_implementation_is_not_called_with_a_stream() {
    with_session("streaming", async |session| {
        let transport = TestTransport::serving(Arc::new(()), session);
        let uploaded: Result<u32, _> = transport
            .client_stream("Ledger.upload", streamed([3_u8]))
            .await;
        let exchanged: Result<TestResponses<u32, _>, _> = transport
            .bidi_stream("Ledger.exchange", streamed([3_u8]))
            .await;

        assert_refused(responses(&transport).await, "Ledger.watch");
        assert_refused(uploaded, "Ledger.upload");
        assert_refused(exchanged, "Ledger.exchange");
        assert!(transport.take_sent().is_none());
    })
    .await;
}
