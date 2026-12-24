#![deny(deprecated)]

use upwell_test_macros::test_spec;
use upwell_test_utils::protocol::spec::TestTransport;

/// A spec with a deprecated operation.
#[test_spec]
trait LedgerApi {
    #[deprecated(note = "use `record`")]
    #[tagged]
    async fn store(&self) -> u32;
}

/// A deprecated spec.
#[test_spec]
#[deprecated(note = "use `LedgerApi`")]
trait BookApi {}

async fn call(client: &LedgerApiClient<TestTransport>) {
    let _ = client.store(()).await;
    let _ = client.store_with_tag((), "a").await;
}

fn main() {
    let _ = call;
    let _ = BookApiClient::new(TestTransport::new());
}
