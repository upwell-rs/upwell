//! Failures while reading or resolving a contract.

use semver::{Version, VersionReq};
use thiserror::Error;

use crate::Marker;

/// A contract file that cannot be used.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ContractError {
    /// The file is not a contract.
    #[error("the contract is not valid: {0}")]
    Json(#[from] serde_json::Error),

    /// The file was written for another major version of the schema.
    #[error("the contract has schema {actual}, but {required} is needed")]
    IncompatibleSchema {
        /// Schema of the file.
        actual: Version,
        /// Schemas that can be read.
        required: VersionReq,
    },

    /// Two operations of one service share a name.
    #[error("the {protocol} service `{service}` has two operations named `{operation}`")]
    DuplicateOperation {
        /// Protocol of the service.
        protocol: String,
        /// Name of the service.
        service: String,
        /// The repeated operation.
        operation: String,
    },

    /// The compiler printed a record in a form that this version does not know.
    #[error("the compiler's output for `{function}` holds no record")]
    MissingRecord {
        /// The generated function.
        function: String,
    },

    /// A record was written by another version of a handler macro.
    #[error("the record in `{function}` is not valid: {source}")]
    Record {
        /// The generated function.
        function: String,
        /// Why the record could not be read.
        source: serde_json::Error,
    },

    /// A type of an operation has no path.
    #[error(transparent)]
    Type(#[from] ResolveError),
}

/// A record whose types cannot be read from the compiler's output.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum ResolveError {
    /// The compiler did not print the marker function. The record belongs to another build.
    #[error("the compiler printed no type for `{marker}`; build the app again")]
    MissingMarker {
        /// The marker that was looked up.
        marker: Marker,
    },

    /// Two marker functions with one name have different types.
    #[error("`{marker}` names two types, `{first}` and `{second}`")]
    AmbiguousMarker {
        /// The shared marker.
        marker: Marker,
        /// The type found first.
        first: String,
        /// The other type.
        second: String,
    },

    /// The type has no name that can be written in source, such as `impl Trait` or a closure.
    #[error("`{ty}` has no name that a client could use")]
    Unnameable {
        /// The type as the compiler prints it.
        ty: String,
    },

    /// The type is made of more paths than a marker can describe.
    #[error("`{ty}` has more than {max} paths; give a part of it a named type", max = crate::scan::MAX_PATHS)]
    TooManyPaths {
        /// The type as the compiler prints it.
        ty: String,
    },
}
