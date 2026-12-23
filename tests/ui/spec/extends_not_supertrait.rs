use upwell_test_macros::test_spec;

#[test_spec]
trait HealthApi {
    async fn check(&self) -> bool;
}

#[test_spec(extends(HealthApi))]
trait AdminApi {
    async fn reset(&self);
}

fn main() {}
