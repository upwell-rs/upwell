use upwell_test_macros::test_spec;

/// A spec whose name in snake case cannot name a module.
#[test_spec]
trait Super {
    #[op]
    async fn check(&self);
}

fn main() {}
