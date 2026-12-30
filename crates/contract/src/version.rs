//! Version of the contract file.
//!
//! It is independent of the package version. Bump the minor for additions that older readers can
//! ignore, and the major for breaking changes. A reader accepts its own major version only.

use semver::{Version, VersionReq};

/// Contract schema version written by this package.
pub const CONTRACT_SCHEMA_VERSION: Version = Version::new(1, 0, 0);

pub(crate) fn schema_requirement() -> VersionReq {
    VersionReq::parse(&format!("^{}", CONTRACT_SCHEMA_VERSION.major))
        .expect("the contract schema requirement is valid")
}
