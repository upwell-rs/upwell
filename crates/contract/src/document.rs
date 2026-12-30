//! The contract of one service.

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::raw::Header;
use crate::version::same_major;
use crate::{CONTRACT_SCHEMA_VERSION, ContractError, Protocol, ProtocolId, TypePath};

/// Everything a client of one service needs to know.
///
/// `P` defines what belongs to the protocol. `T` is how a type is named: a [`TypePath`] in a file,
/// and a [`Marker`](crate::Marker) in the record that a handler macro writes.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct Contract<P: Protocol, T = TypePath> {
    /// Version of the shared part of the file.
    pub schema: Version,
    /// The protocol, and the version of its part.
    pub protocol: ProtocolId,
    /// Name of the service in the app.
    pub name: String,
    /// What the protocol knows about the service.
    pub attributes: P::Service,
    /// The operations, in the order the app declares them.
    pub operations: Vec<Operation<P, T>>,
}

/// One callable operation.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct Operation<P: Protocol, T = TypePath> {
    /// Name of the operation.
    pub name: String,
    /// What the protocol knows about the operation.
    pub attributes: P::Operation,
    /// The values a caller sends.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<Input<P, T>>,
    /// What a successful call returns.
    pub output: Output<P, T>,
    /// The errors the protocol knows about. Any other error reaches the caller without a typed
    /// body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<ErrorCase<P, T>>,
}

/// One value a caller sends.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct Input<P: Protocol, T = TypePath> {
    /// Name of the parameter.
    pub name: String,
    /// Type of the value.
    #[serde(rename = "type")]
    pub ty: T,
    /// Whether the caller sends a stream of values.
    #[serde(default, skip_serializing_if = "is_false")]
    pub stream: bool,
    /// What the protocol knows about the input.
    pub attributes: P::Input,
}

/// What a successful call returns.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct Output<P: Protocol, T = TypePath> {
    /// Type of the value.
    #[serde(rename = "type")]
    pub ty: T,
    /// Whether the call returns a stream of values.
    #[serde(default, skip_serializing_if = "is_false")]
    pub stream: bool,
    /// What the protocol knows about the output.
    pub attributes: P::Output,
}

/// One kind of failure.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct ErrorCase<P: Protocol, T = TypePath> {
    /// What the caller receives with it.
    pub body: ErrorBody<T>,
    /// What the protocol knows about the error.
    pub attributes: P::Error,
}

/// The body of a failure.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ErrorBody<T = TypePath> {
    /// No body.
    Empty,
    /// A body of a known type.
    Type(T),
    /// A body whose type the protocol does not know. The caller gets it undecoded.
    Dynamic,
}

impl<P: Protocol, T> Contract<P, T> {
    /// Describes a service in the current version of the format.
    pub fn new(
        name: impl Into<String>,
        attributes: P::Service,
        operations: Vec<Operation<P, T>>,
    ) -> Self {
        Self {
            schema: CONTRACT_SCHEMA_VERSION,
            protocol: ProtocolId {
                name: P::NAME.to_owned(),
                version: P::VERSION,
            },
            name: name.into(),
            attributes,
            operations,
        }
    }
}

impl<P: Protocol, T: Serialize> Contract<P, T> {
    /// Writes the contract. The same contract always gives the same text.
    pub fn to_json(&self) -> Result<String, ContractError> {
        let mut json = serde_json::to_string_pretty(self)?;

        json.push('\n');

        Ok(json)
    }
}

impl<P: Protocol> Contract<P> {
    /// Reads the contract of a service of the protocol `P`.
    pub fn from_json(json: &str) -> Result<Self, ContractError> {
        let protocol = Header::read(json)?.protocol;
        let required = same_major(&P::VERSION);

        if protocol.name != P::NAME {
            return Err(ContractError::OtherProtocol {
                actual: protocol.name,
                expected: P::NAME,
            });
        }

        if !required.matches(&protocol.version) {
            return Err(ContractError::IncompatibleProtocol {
                protocol: protocol.name,
                actual: protocol.version,
                required,
            });
        }

        Ok(serde_json::from_str(json)?)
    }
}

fn is_false(value: &bool) -> bool {
    !value
}

#[cfg(test)]
mod tests;
