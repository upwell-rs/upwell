//! The contract of an Upwell app: its operations, their types and their errors, in a file that a
//! client can be generated from without the app.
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
//! 2. The macro also generates a function, named by [`record_function`], that returns the text of
//!    [`Service::to_record`]. It describes the service with markers in place of types.
//! 3. The app is compiled with [`MARKER_COMPILER_ARGS`]. The compiler prints each record, and the
//!    signature of each marker function with the public path of every type in it.
//! 4. [`read_services`] puts the two together.
//!
//! A type that a client cannot reach still gets its path. Using it is then an ordinary Rust error
//! in the client. The same goes for a dependency that the app renames with `extern crate a as b`,
//! which the compiler prints as `b`. A dependency renamed in `Cargo.toml` keeps its real name.

mod compiler;
mod document;
mod error;
mod marker;
mod path;
mod record;
mod scan;
mod version;

pub use compiler::{CONTRACT_ENV, MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV, MarkerTypes};
pub use document::{Contract, ErrorBody, ErrorCase, Input, Operation, Output, Service};
pub use error::{ContractError, ResolveError};
pub use marker::Marker;
pub use path::TypePath;
pub use record::{read_services, record_function};
pub use scan::local_paths;
pub use version::CONTRACT_SCHEMA_VERSION;

/// JSON value of a protocol's own attributes.
pub use serde_json::Value as JsonValue;
