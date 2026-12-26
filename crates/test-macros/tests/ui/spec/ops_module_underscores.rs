use upwell_test_macros::test_spec;

/// A spec whose name has nothing to name a module after.
#[test_spec]
trait __ {
    #[op]
    async fn check(&self);
}

fn main() {}
