use upwell_test_macros::test_handlers;

mod greeting {
    /// A trait without the macro of a spec.
    pub trait Greeter {
        fn greet(&self) -> String;
    }
}

/// An implementation of the trait.
struct English;

#[test_handlers]
impl greeting::Greeter for English {
    fn greet(&self) -> String {
        "hello".to_owned()
    }
}

fn main() {}
