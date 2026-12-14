//! Versioned protocol-neutral documents exchanged with Upwell developer tooling.
//!
//! The schema contains only stable textual identities and JSON data. It deliberately has no
//! dependency on application runtime state, Clap, Cargo metadata, or a concrete protocol.

mod cli;
mod diagnostic;
mod document;
mod identity;
mod preview;
mod probe;
mod resource;
mod version;

pub use cli::*;
pub use diagnostic::*;
pub use document::*;
pub use identity::*;
pub use preview::*;
pub use probe::*;
pub use resource::*;
pub use version::TOOLING_SCHEMA_VERSION;
pub(crate) use version::schema_requirement;

/// JSON value used by opaque protocol and plugin facets.
pub use serde_json::Value as JsonValue;

/// Exact hidden process argument used to request one target-local tooling probe.
pub const TOOLING_PROBE_ARGUMENT: &str = "--__upwell-tooling-probe-v1";

/// Environment variable containing the response file path for a target-local tooling probe.
pub const TOOLING_PROBE_OUTPUT_ENV: &str = "UPWELL_TOOLING_PROBE_OUTPUT";

/// Environment variable containing the Cargo package name selected by the tooling invoker.
pub const TOOLING_PROBE_PACKAGE_NAME_ENV: &str = "UPWELL_TOOLING_PROBE_PACKAGE_NAME";

/// Environment variable containing the selected Cargo package version.
pub const TOOLING_PROBE_PACKAGE_VERSION_ENV: &str = "UPWELL_TOOLING_PROBE_PACKAGE_VERSION";

/// Environment variable containing the selected Cargo package manifest path.
pub const TOOLING_PROBE_MANIFEST_PATH_ENV: &str = "UPWELL_TOOLING_PROBE_MANIFEST_PATH";

/// Environment variable containing the Cargo binary target selected by the tooling invoker.
pub const TOOLING_PROBE_BINARY_NAME_ENV: &str = "UPWELL_TOOLING_PROBE_BINARY_NAME";

/// Document facet holding the JSON Schema (2020-12) of the whole configuration tree, with every
/// binding nested at its path and the template grammar under `x-upwell-templating`.
pub const CONFIG_SCHEMA_FACET: &str = "framework/config-schema";

/// Resource-local suffix of the facet holding one config binding's JSON Schema; the full facet
/// id is `<binding resource id>/config-schema`.
pub const CONFIG_BINDING_SCHEMA_FACET: &str = "config-schema";

/// Schema version of the [`CONFIG_SCHEMA_FACET`] and [`CONFIG_BINDING_SCHEMA_FACET`] payloads.
pub const CONFIG_SCHEMA_FACET_VERSION: u16 = 1;

fn is_namespaced(value: &str) -> bool {
    let mut parts = value.split('/');

    matches!((parts.next(), parts.next()), (Some(namespace), Some(name)) if !namespace.is_empty() && !name.is_empty())
}

fn is_blank(value: &str) -> bool {
    value.trim().is_empty()
}

#[cfg(test)]
mod tests;
