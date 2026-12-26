use upwell_test_macros::test_spec;

/// A spec that gives `server_only` an argument.
#[test_spec]
trait LedgerApi {
    #[server_only(false)]
    async fn record(&self);
}

/// A spec that gives `server_only` a value.
#[test_spec]
trait HealthApi {
    #[server_only = "no"]
    async fn check(&self);
}

fn main() {}
