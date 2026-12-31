//! Failures while reading or resolving a contract.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use semver::{Version, VersionReq};
use thiserror::Error;

use crate::{Marker, TypePath};

/// A contract file that cannot be used.
#[derive(Debug, Error)]
#[must_use]
#[non_exhaustive]
pub enum ContractError {
    /// The file is not a contract.
    #[error("the contract is not valid: {0}")]
    Json(#[from] serde_json::Error),

    /// The file was written for an incompatible version of the schema.
    #[error("the contract has schema {actual}, but {required} is needed")]
    IncompatibleSchema {
        /// Schema of the file.
        actual: Version,
        /// Schemas that can be read.
        required: VersionReq,
    },

    /// The file belongs to another protocol.
    #[error("the contract is for `{actual}`, not `{expected}`")]
    OtherProtocol {
        /// Protocol of the file.
        actual: String,
        /// Protocol that was asked for.
        expected: &'static str,
    },

    /// The protocol's own part was written for an incompatible version.
    #[error("the contract has version {actual} of `{protocol}`, but {required} is needed")]
    IncompatibleProtocol {
        /// Protocol of the file.
        protocol: String,
        /// Version of its part.
        actual: Version,
        /// Versions that can be read.
        required: VersionReq,
    },

    /// A name cannot be used as a file name.
    #[error("`{name}` cannot name a contract; use ASCII letters, digits, `_` and `-`")]
    InvalidName {
        /// Name of the protocol or service.
        name: String,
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

    /// Two services of one protocol have the same name, and so the same file.
    #[error("the crate has two {protocol} services named `{service}`")]
    DuplicateService {
        /// Protocol of the services.
        protocol: String,
        /// Name that they share.
        service: String,
    },

    /// One service cannot be described.
    #[error("the service `{service}` has no contract: {source}")]
    Service {
        /// Protocol of the service.
        protocol: String,
        /// Name of the service.
        service: String,
        /// What is wrong with it.
        source: Box<ContractError>,
    },

    /// The compiler printed a record in a form that this version does not know.
    #[error("the compiler's output for `{function}` holds no record")]
    MissingRecord {
        /// The generated function.
        function: String,
    },

    /// A type of the record has no path.
    #[error(transparent)]
    Type(#[from] ResolveError),
}

/// A record whose types cannot be read from the compiler's output.
#[derive(Clone, Debug, Error, PartialEq)]
#[must_use]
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
        first: TypePath,
        /// The other type.
        second: TypePath,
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

/// The contracts of a crate could not be written.
#[derive(Debug, Error)]
#[must_use]
#[non_exhaustive]
pub enum WriteError {
    /// The compiler rejected the crate, usually for a reason that its normal build reports too.
    #[error("the crate does not compile; see `{}`", log.display())]
    Compiler {
        /// What the compiler reported.
        log: PathBuf,
    },

    /// The compiler that builds the crate could not be found, to run it again.
    #[error("cannot find the compiler that builds the crate: {source}")]
    CurrentCompiler {
        /// What went wrong.
        source: io::Error,
    },

    /// The build uses an argument that is not text, such as a path in another encoding.
    #[error("the compiler's argument {argument:?} is not valid Unicode")]
    Argument {
        /// The argument.
        argument: OsString,
    },

    /// A folder was given, but the build tool does not say where the package is.
    #[error("`{}` is relative to the package, but `CARGO_MANIFEST_DIR` is not set", folder.display())]
    UnknownPackage {
        /// The folder.
        folder: PathBuf,
    },

    /// A file or program could not be used.
    #[error("cannot use `{}`: {source}", path.display())]
    File {
        /// The file, directory or program.
        path: PathBuf,
        /// What went wrong.
        source: io::Error,
    },
}

impl WriteError {
    pub(crate) fn file(path: &Path, source: io::Error) -> Self {
        Self::File {
            path: path.to_path_buf(),
            source,
        }
    }
}
