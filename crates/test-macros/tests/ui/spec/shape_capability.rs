use upwell_test_macros::test_spec;

/// A spec with operations whose client methods call another shape than they have.
#[test_spec]
trait LedgerApi {
    #[shape(ServerStreaming, client = Unary)]
    async fn watch(&self) -> u32;

    #[shape(Unary, client = Bidi)]
    async fn record(&self) -> u32;

    #[shape(Message, client = ServerStreaming)]
    async fn notify(&self) -> u32;
}

fn main() {}
