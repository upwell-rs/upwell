use upwell_test_macros::{test_handlers, test_spec};

/// A generic spec with an operation.
#[test_spec]
trait Same<T: Send + 'static> {
    #[op]
    async fn same(&self, other: T) -> bool;
}

/// An implementation whose client has no name.
struct Missing;

#[test_handlers(client = pub)]
impl Same<u8> for Missing {
    async fn same(&self, _other: u8) -> bool {
        true
    }
}

/// An implementation whose client is named by a string.
struct Text;

#[test_handlers(client = "TextClient")]
impl Same<u8> for Text {
    async fn same(&self, _other: u8) -> bool {
        true
    }
}

/// An implementation whose client is named by a path.
struct Pathed;

#[test_handlers(client = pub clients::PathedClient)]
impl Same<u8> for Pathed {
    async fn same(&self, _other: u8) -> bool {
        true
    }
}

/// An implementation with two clients.
struct Twice;

#[test_handlers(client = OneClient, client = TwoClient)]
impl Same<u8> for Twice {
    async fn same(&self, _other: u8) -> bool {
        true
    }
}

/// An implementation whose client would have to name `Self`.
struct Own;

#[test_handlers(client = OwnClient)]
impl Same<Self> for Own {
    async fn same(&self, _other: Self) -> bool {
        true
    }
}

/// A type whose block implements no spec.
struct Inherent;

#[test_handlers(client = InherentClient)]
impl Inherent {}

fn main() {}
