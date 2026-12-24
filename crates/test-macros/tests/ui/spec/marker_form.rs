use upwell_test_macros::test_spec;

/// A spec with markers in a form they do not have.
#[test_spec]
trait LedgerApi {
    #[tagged(yes)]
    async fn record(&self);

    #[shape(Unary, server = Unary)]
    async fn restart(&self);

    #[shape(Unary, client = Many)]
    async fn check(&self);

    #[shape(Unary, client = Unary, client = Bidi)]
    async fn read(&self);

    #[tagged]
    #[server_only]
    async fn compact(&self);
}

fn main() {}
