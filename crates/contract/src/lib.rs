//! The contract of one service, such as an HTTP controller, in a file that a client can be generated
//! from without the app.
//!
//! [`Contract`] holds what every client needs: the operations with the types they take, return and
//! fail with. Everything else belongs to the protocol, which defines it as Rust types in a
//! [`Protocol`] implementation. A protocol shares that implementation between the macro that
//! describes its handlers and the macro that generates its clients.
//!
//! A type is named by the path a client can import it by, such as `::shop_types::Order`. That path
//! comes from the compiler. Nothing here reads Rust source or repeats the rules of imports, `cfg`
//! or macros:
//!
//! 1. When [`CONTRACT_ENV`] is set, a handler macro generates one empty function per type, named by
//!    a [`Marker`]. It takes the type exactly as the handler writes it, and returns an array whose
//!    length tells which paths in the type are the app's own:
//!
//!    ```ignore
//!    fn __upwell_type_x(_: Order) -> [(); crate::__upwell_contract::Paths::<Order>::LOCAL] {
//!        loop {}
//!    }
//!    ```
//!
//! 2. The macro also generates a function, named by [`record_function`], that returns the text of a
//!    `Contract<P, Marker>`. The record and its markers are in the same module.
//! 3. `upwell::finish!()` calls [`write_contracts`] during every build of the crate. It runs the
//!    compiler a second time, with [`MARKER_COMPILER_ARGS`]. In that run `finish!` expands to
//!    [`MARKER_SUPPORT`]. The compiler prints each record, and the signature of each marker
//!    function with the public path of every type in it.
//! 4. [`read_contracts`] puts the paths in place of the markers, whatever the protocol.
//!
//! A type that a client cannot reach still gets its path. Using it is then an ordinary Rust error
//! in the client. The same goes for a dependency that the app renames with `extern crate a as b`,
//! which the compiler prints as `b`. A dependency renamed in `Cargo.toml` keeps its real name.

mod compiled_crate;
mod compiler_call;
mod contract;
mod contract_files;
mod error;
mod json;
mod marker;
mod marker_types;
mod path;
mod protocol;
mod raw;
mod record;
mod scan;
#[cfg(test)]
mod test_protocol;
mod uncached_build;
mod version;
mod write_contracts;

pub use compiled_crate::CompiledCrate;
pub use contract::{Contract, ErrorBody, ErrorCase, Input, Operation, Output};
pub use error::{ContractError, ResolveError, WriteError};
pub use marker::Marker;
pub use marker_types::{
    CONTRACT_ENV, MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV, MARKER_COMPILER_ENV_VALUE,
    MARKER_SUPPORT, MARKER_SUPPORT_MODULE, MarkerTypes,
};
pub use path::TypePath;
pub use protocol::{Attributes, Protocol, ProtocolId};
pub use raw::{Joined, RawContract};
pub use record::{read_contracts, record_function};
pub use scan::local_paths;
pub use version::CONTRACT_SCHEMA_VERSION;
pub use write_contracts::{WrittenContracts, write_contracts};

/// Compiles the example in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
