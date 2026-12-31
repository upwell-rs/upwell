//! What a protocol adds to a contract.

use std::fmt::Debug;

use semver::Version;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The protocol-owned part of a contract, as Rust types.
///
/// Implement it for an empty type that names the protocol. Use `()` for what the protocol has
/// nothing to say about.
pub trait Protocol: Clone + Debug + PartialEq {
    /// What the protocol knows about a service, such as the base path of a controller.
    type Service: Attributes;
    /// What it knows about an operation, such as the method and path of a route.
    type Operation: Attributes;
    /// What it knows about an input, such as the part of the request that carries it.
    type Input: Attributes;
    /// What it knows about the output, such as its status.
    type Output: Attributes;
    /// What it knows about an error, such as its status.
    type Error: Attributes;

    /// Name of the protocol. It is also the name of its directory, so it has only ASCII letters,
    /// digits, `_` and `-`.
    const NAME: &'static str;
    /// Version of the types above. Raise the minor for additions that older readers can ignore,
    /// and the major for breaking changes. Before 1.0, raise the patch and the minor instead.
    const VERSION: Version;
}

/// What the types of a [`Protocol`] must implement. Every type that can be is one.
///
/// A type always writes the same value as the same JSON, so that an unchanged service keeps its
/// file. Use a `BTreeMap` for a map, because a `HashMap` has no fixed order.
pub trait Attributes: Clone + Debug + PartialEq + Serialize + DeserializeOwned {}

impl<T: Clone + Debug + PartialEq + Serialize + DeserializeOwned> Attributes for T {}

/// The protocol that a contract was written for.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ProtocolId {
    /// Name of the protocol.
    pub name: String,
    /// Version of its part of the file.
    pub version: Version,
}

impl ProtocolId {
    /// The name and current version of the protocol `P`.
    #[must_use]
    pub fn of<P: Protocol>() -> Self {
        Self {
            name: P::NAME.to_owned(),
            version: P::VERSION,
        }
    }
}
