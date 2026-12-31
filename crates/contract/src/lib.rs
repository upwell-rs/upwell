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
//! 1. A handler macro writes a `Contract<P, Marker>`. Next to it, it generates one empty function
//!    per type, named by the [`Marker`]. It returns the type exactly as the handler writes it,
//!    together with an array whose length tells which paths are the app's own:
//!
//!    ```ignore
//!    fn __upwell_type_x() -> (Order, [(); local_paths(type_name::<Order>(), module_path!())]) {
//!        loop {}
//!    }
//!    ```
//!
//! 2. The app is compiled with [`MARKER_COMPILER_ARGS`]. The compiler prints the signature of each
//!    of those functions with the public path of every type in it.
//! 3. [`MarkerTypes`] reads those signatures, and [`RawContract::resolve`] puts the paths in place
//!    of the markers, whatever the protocol.
//!
//! A type that a client cannot reach still gets its path. Using it is then an ordinary Rust error
//! in the client. The same goes for a dependency that the app renames with `extern crate a as b`,
//! which the compiler prints as `b`. A dependency renamed in `Cargo.toml` keeps its real name.

mod contract;
mod error;
mod json;
mod marker;
mod marker_types;
mod path;
mod protocol;
mod raw;
mod scan;
#[cfg(test)]
mod test_protocol;
mod version;

pub use contract::{Contract, ErrorBody, ErrorCase, Input, Operation, Output};
pub use error::{ContractError, ResolveError};
pub use marker::Marker;
pub use marker_types::{
    MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV, MARKER_COMPILER_ENV_VALUE, MarkerTypes,
};
pub use path::TypePath;
pub use protocol::{Attributes, Protocol, ProtocolId};
pub use raw::{Joined, RawContract};
pub use scan::local_paths;
pub use version::CONTRACT_SCHEMA_VERSION;

/// Compiles the example in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
