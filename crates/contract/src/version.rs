//! Version of the contract file.
//!
//! It is independent of the package version. Bump the minor for additions that older readers can
//! ignore, and the major for breaking changes. A reader accepts its own major version only.

use semver::{Version, VersionReq};

/// Contract schema version written by this package.
pub const CONTRACT_SCHEMA_VERSION: Version = Version::new(1, 0, 0);

/// The versions that a reader of `current` accepts.
pub(crate) fn same_major(current: &Version) -> VersionReq {
    VersionReq::parse(&format!("^{}", current.major)).expect("a major version is a requirement")
}
