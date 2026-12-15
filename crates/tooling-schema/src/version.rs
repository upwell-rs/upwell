//! Version of the tooling schema and the policy that decides which documents are readable.
//!
//! The schema version is independent of the package version, so the package can carry a
//! pre-release version without changing what the schema promises. Bump
//! [`TOOLING_SCHEMA_VERSION`] when the schema changes: the minor for additions that older readers
//! can ignore, the major for breaking changes.
//!
//! A reader accepts every release from [`OLDEST_READABLE_SCHEMA`] up to, but excluding, the next
//! major version. Build metadata is ignored, and pre-release versions are never accepted, because
//! their content is not stable. Raise [`OLDEST_READABLE_SCHEMA`] only when support for older
//! documents within the same major version is dropped.

use semver::{Version, VersionReq};

/// Tooling schema version published by this package.
pub const TOOLING_SCHEMA_VERSION: Version = Version::new(1, 0, 0);

const OLDEST_READABLE_SCHEMA: Version = Version::new(1, 0, 0);

pub(crate) fn schema_requirement() -> VersionReq {
    VersionReq::parse(&format!(
        ">={OLDEST_READABLE_SCHEMA},<{}.0.0",
        TOOLING_SCHEMA_VERSION.major + 1
    ))
    .expect("the tooling schema requirement is valid")
}
