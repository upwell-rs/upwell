use upwell_test_macros::test_spec;

/// The spec that is named by `extends`.
#[test_spec]
trait HealthApi {
    #[op]
    async fn check(&self) -> bool;
}

/// A spec that extends a spec it has no supertrait of.
#[test_spec(extends(HealthApi))]
trait AdminApi {
    #[op]
    async fn reset(&self);
}

fn main() {}
