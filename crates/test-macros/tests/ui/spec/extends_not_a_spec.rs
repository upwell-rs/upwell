use upwell_test_macros::test_spec;

/// A trait without the macro of a spec.
trait Greeter {}

/// A spec that extends a trait that is no spec.
#[test_spec(extends(Greeter))]
trait AdminApi: Greeter {
    #[op]
    async fn reset(&self);
}

fn main() {}
