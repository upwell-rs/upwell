//! Version of the contract file.
//!
//! It is independent of the package version. Bump the minor for additions that older readers can
//! ignore, and the major for breaking changes. A reader accepts its own major version only.
//!
//! Before 1.0, bump the patch for additions and the minor for breaking changes, as Cargo does. A
//! reader then accepts its own minor version only.

use semver::{Version, VersionReq};

/// Contract schema version written by this package.
pub const CONTRACT_SCHEMA_VERSION: Version = Version::new(0, 1, 0);

/// The versions that a reader of `current` accepts. They include older additions, because a reader
/// has a default for a field that is missing.
pub(crate) fn compatible(current: &Version) -> VersionReq {
    let version = match current.major {
        0 => format!("^0.{}", current.minor),
        major => format!("^{major}"),
    };

    VersionReq::parse(&version).expect("the first parts of a version are a requirement")
}

#[cfg(test)]
mod tests;
