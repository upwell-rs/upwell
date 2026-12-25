mod greeting {
    use upwell_test_macros::test_spec;

    /// A request that only the crate can name.
    pub(crate) struct Greeting;

    /// A spec that is more visible than one of the parameters of its operation.
    #[test_spec]
    pub trait Greeter {
        async fn greet(&self, times: u8, name: Greeting, loud: bool) -> u8;
    }
}

fn main() {}
