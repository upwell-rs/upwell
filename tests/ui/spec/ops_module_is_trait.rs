use upwell_test_macros::test_spec;

/// A spec whose name is already in snake case.
#[test_spec]
trait greeter {
    async fn greet(&self);
}

/// A spec whose `ops` argument names the trait itself.
#[test_spec(ops = Caller)]
trait Caller {
    async fn call(&self);
}

fn main() {}
