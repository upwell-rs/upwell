use upwell_test_macros::test_spec;

/// A spec with operations that repeat a marker.
#[test_spec]
trait LedgerApi {
    #[shape(Unary)]
    #[shape(Bidi)]
    async fn record(&self);

    #[audited]
    #[audited]
    async fn restart(&self);

    #[tagged]
    #[tagged]
    async fn check(&self);
}

fn main() {}
