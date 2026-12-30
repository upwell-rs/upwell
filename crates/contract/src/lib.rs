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
//!    a [`Marker`]. It returns the type exactly as the handler writes it, together with an array
//!    whose length tells which paths are the app's own:
//!
//!    ```ignore
//!    fn __upwell_type_x() -> (Order, [(); local_paths(type_name::<Order>(), module_path!())]) {
//!        loop {}
//!    }
//!    ```
//!
//! 2. The macro also generates a function, named by [`record_function`], that returns the text of a
//!    `Contract<P, Marker>`. The record and its markers are in the same module.
//! 3. The app is compiled with [`MARKER_COMPILER_ARGS`]. The compiler prints each record, and the
//!    signature of each marker function with the public path of every type in it.
//! 4. [`read_contracts`] puts the paths in place of the markers, whatever the protocol.
//!
//! A type that a client cannot reach still gets its path. Using it is then an ordinary Rust error
//! in the client. The same goes for a dependency that the app renames with `extern crate a as b`,
//! which the compiler prints as `b`. A dependency renamed in `Cargo.toml` keeps its real name.

#[cfg(feature = "document")]
mod compiler;
#[cfg(feature = "document")]
mod document;
#[cfg(feature = "document")]
mod error;
#[cfg(feature = "document")]
mod marker;
#[cfg(feature = "document")]
mod path;
#[cfg(feature = "document")]
mod protocol;
#[cfg(feature = "document")]
mod raw;
#[cfg(feature = "document")]
mod record;
mod scan;
#[cfg(all(test, feature = "document"))]
mod test_protocol;
#[cfg(feature = "document")]
mod version;

#[cfg(feature = "document")]
pub use compiler::{CONTRACT_ENV, MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV, MarkerTypes};
#[cfg(feature = "document")]
pub use document::{Contract, ErrorBody, ErrorCase, Input, Operation, Output};
#[cfg(feature = "document")]
pub use error::{ContractError, ResolveError};
#[cfg(feature = "document")]
pub use marker::Marker;
#[cfg(feature = "document")]
pub use path::TypePath;
#[cfg(feature = "document")]
pub use protocol::{Attributes, Protocol, ProtocolId};
#[cfg(feature = "document")]
pub use raw::RawContract;
#[cfg(feature = "document")]
pub use record::{read_contracts, record_function};
pub use scan::local_paths;
#[cfg(feature = "document")]
pub use version::CONTRACT_SCHEMA_VERSION;

/// Compiles the example in the README.
#[cfg(all(doctest, feature = "document"))]
#[doc = include_str!("../README.md")]
struct Readme;
