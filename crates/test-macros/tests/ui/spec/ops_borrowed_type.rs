use upwell_test_macros::test_spec;

/// A spec with an operation that borrows its parameter.
#[test_spec]
trait Greeter {
    #[op]
    async fn greet(&self, name: &str);
}

/// A spec with an operation that names a lifetime.
#[test_spec]
trait Caller {
    #[op]
    async fn call<'a>(&self, name: &'a str);
}

fn main() {}
