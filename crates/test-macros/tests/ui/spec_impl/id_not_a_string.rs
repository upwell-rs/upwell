use upwell_test_macros::{test_handlers, test_spec};

/// A spec with an operation.
#[test_spec]
trait HealthApi {
    #[op]
    async fn check(&self) -> bool;
}

/// The number of a service, which is no address.
const NUMBER: u32 = 7;

/// An implementation whose id is a number.
struct Literal;

#[test_handlers(id = 7)]
impl HealthApi for Literal {
    async fn check(&self) -> bool {
        true
    }
}

/// An implementation whose id is the path of a number.
struct Constant;

#[test_handlers(id = NUMBER)]
impl HealthApi for Constant {
    async fn check(&self) -> bool {
        true
    }
}

/// A type with two ids.
struct Twice;

#[test_handlers(id = "one", id = "two")]
impl HealthApi for Twice {
    async fn check(&self) -> bool {
        true
    }
}

/// A type whose block implements no spec.
struct Inherent;

#[test_handlers(id = "inherent")]
impl Inherent {}

fn main() {}
