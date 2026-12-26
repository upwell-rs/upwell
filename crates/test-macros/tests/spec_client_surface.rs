//! What a generated client offers beside its operations, and its methods of every call shape,
//! through the test protocol's `#[test_spec]`.

#![cfg(all(feature = "server", feature = "client"))]

use std::sync::Arc;

use upwell::spec::SpecClient;
use upwell_test_macros::test_spec;
use upwell_test_utils::protocol::spec::{TestTransport, streamed};

/// A spec with an operation of every call shape, each with a tagged sibling.
#[test_spec]
pub trait FeedApi {
    /// Reads the latest entry.
    #[tagged]
    async fn latest(&self, topic: u8) -> u32;

    /// Follows the entries.
    #[shape(ServerStreaming)]
    #[tagged]
    async fn watch(&self, topic: u8) -> u32;

    /// Adds entries and returns their number.
    #[shape(ClientStreaming)]
    #[tagged]
    async fn upload(&self, entry: u32) -> u32;

    /// Answers every entry.
    #[shape(Bidi)]
    #[tagged]
    async fn exchange(&self, entry: u32) -> u32;
}

/// A spec that extends one with an operation of every call shape.
#[test_spec(extends(FeedApi))]
pub trait NewsApi: FeedApi {
    /// Whether there is news.
    #[op]
    async fn check(&self) -> bool;
}

/// A spec whose operations have the names of the framework's methods.
#[test_spec]
pub trait FreightApi {
    /// The number of transports.
    #[op]
    async fn transport(&self) -> u32;

    /// Whether the freight is over.
    #[op]
    async fn over(&self) -> bool;

    /// The number of clones.
    #[op]
    async fn clone(&self) -> u32;
}

/// A client of the feed, reached through an accessor of `client`, with the replies 1 and 2 queued.
fn feed(client: &NewsApiClient<TestTransport>) -> FeedApiClient<TestTransport, &TestTransport> {
    client.transport().reply(1_u32);
    client.transport().reply(2_u32);

    client.feed_api()
}

/// Compiles for a value that can be sent to another thread.
fn assert_send(_: &impl Send) {}

/// Asserts that every call of the feed over `$client` can be sent to another thread.
macro_rules! assert_calls_are_send {
    ($client:expr) => {
        let client = $client;

        assert_send(&client.latest((7,)));
        assert_send(&client.watch((7,)));
        assert_send(&client.upload(streamed([(3,)])));
        assert_send(&client.exchange(streamed([(3,)])));
        assert_send(&client.latest_with_tag((7,), "a"));
        assert_send(&client.watch_with_tag((7,), "a"));
        assert_send(&client.upload_with_tag(streamed([(3,)]), "a"));
        assert_send(&client.exchange_with_tag(streamed([(3,)]), "a"));
    };
}

#[tokio::test]
async fn an_operation_named_transport_is_a_client_method() {
    let client = FreightApiClient::new(TestTransport::new());
    let transport = SpecClient::transport(&client);

    transport.reply(3_u32);
    transport.reply(true);
    transport.reply(4_u32);

    let transports = client.transport(()).await;
    let over = client.over(()).await;
    let clones = client.clone(()).await;

    assert_eq!(transports.expect("a reply is queued"), 3);
    assert!(over.expect("a reply is queued"));
    assert_eq!(clones.expect("a reply is queued"), 4);
    assert_eq!(
        transport.take_sent_as(),
        Some((freight_api::Transport::PATH.to_owned(), ()))
    );
}

#[tokio::test]
async fn a_client_is_cloned_with_its_holder() {
    let transport = Arc::new(TestTransport::new());
    let client = NewsApiClient::<TestTransport, _>::over(Arc::clone(&transport));
    let clone = client.clone();

    drop(client);
    transport.reply(true);

    let checked = clone.check(()).await;

    assert!(checked.expect("a reply is queued"));
    assert!(std::ptr::eq(clone.transport(), &raw const *transport));
}

#[tokio::test]
async fn an_extra_method_is_callable_on_an_accessor_client() {
    let client = NewsApiClient::new(TestTransport::new());
    let latest = feed(&client).latest_with_tag((7,), "urgent").await;

    assert_eq!(latest.expect("a reply is queued"), 1);
    assert_eq!(
        client.transport().take_sent_as(),
        Some(("FeedApi.latest#urgent".to_owned(), (7_u8,)))
    );
}

#[tokio::test]
async fn an_extra_method_of_a_streaming_operation_takes_its_trailing_argument() {
    let client = NewsApiClient::new(TestTransport::new());
    let feed = feed(&client);
    let uploaded = feed.upload_with_tag(streamed([(3,)]), "a").await;
    let watched = feed.watch_with_tag((7,), "b").await;
    let exchanged = feed.exchange_with_tag(streamed([(4,)]), "c").await;

    assert_eq!(uploaded.expect("a reply is queued"), 1);
    assert!(watched.is_ok());
    assert!(exchanged.is_ok());
    assert_eq!(
        client.transport().take_sent_as(),
        Some(("FeedApi.upload#a".to_owned(), vec![(3_u32,)]))
    );
    assert_eq!(
        client.transport().take_sent_as(),
        Some(("FeedApi.watch#b".to_owned(), (7_u8,)))
    );
    assert_eq!(
        client.transport().take_sent_as(),
        Some(("FeedApi.exchange#c".to_owned(), vec![(4_u32,)]))
    );
}

#[tokio::test]
async fn a_server_streaming_operation_gives_a_stream_of_responses() {
    let client = NewsApiClient::new(TestTransport::new());
    let watched = feed(&client).watch((7,)).await.expect("the call is made");

    assert_eq!(watched.all().await.expect("the replies fit"), [1, 2]);
    assert_eq!(
        client.transport().take_sent_as(),
        Some((feed_api::Watch::PATH.to_owned(), (7_u8,)))
    );
}

#[tokio::test]
async fn a_client_streaming_operation_takes_a_stream_of_requests() {
    let client = NewsApiClient::new(TestTransport::new());
    let uploaded = feed(&client).upload(streamed([(3,), (4,)])).await;

    assert_eq!(uploaded.expect("a reply is queued"), 1);
    assert_eq!(
        client.transport().take_sent_as(),
        Some((feed_api::Upload::PATH.to_owned(), vec![(3_u32,), (4,)]))
    );
}

#[tokio::test]
async fn a_bidirectional_operation_streams_both_ways() {
    let client = NewsApiClient::new(TestTransport::new());
    let exchanged = feed(&client)
        .exchange(streamed([(3,), (4,)]))
        .await
        .expect("the call is made");

    assert_eq!(exchanged.all().await.expect("the replies fit"), [1, 2]);
    assert_eq!(
        client.transport().take_sent_as(),
        Some((feed_api::Exchange::PATH.to_owned(), vec![(3_u32,), (4,)]))
    );
}

#[test]
fn a_client_call_is_send_for_both_holders() {
    let owning = FeedApiClient::new(TestTransport::new());
    let news = NewsApiClient::new(TestTransport::new());

    assert_calls_are_send!(&owning);
    assert_calls_are_send!(news.feed_api());
}
