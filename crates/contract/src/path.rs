//! Types as a client can write them.

use std::fmt::{self, Display};

use serde::{Deserialize, Serialize};

use crate::ResolveError;
use crate::scan::{MAX_PATHS, next_path};

/// A type with an absolute path for every name in it, such as `::shop::Page<::shop::Order>`.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct TypePath(String);

impl TypePath {
    /// Wraps a type that already has absolute paths.
    pub fn new(ty: impl Into<String>) -> Self {
        Self(ty.into())
    }

    /// The type as Rust source.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Makes the paths of a type that the compiler printed absolute.
    ///
    /// The compiler starts a path with the crate, or with a module of `crate_name` for a type of
    /// the crate it compiles. `local` has a bit for each path that tells the two apart, from
    /// [`local_paths`](crate::local_paths).
    pub(crate) fn from_compiler(
        ty: &str,
        crate_name: &str,
        local: usize,
    ) -> Result<Self, ResolveError> {
        let is_opaque = ty.split([' ', '<', '(']).any(|word| word == "impl");

        if is_opaque || ty.contains(['{', '@']) {
            return Err(ResolveError::Unnameable { ty: ty.to_owned() });
        }

        let mut absolute = String::with_capacity(ty.len() + 16);
        let mut copied = 0;
        let mut index = 0;

        while let Some((start, end)) = next_path(ty.as_bytes(), copied) {
            if index == MAX_PATHS {
                return Err(ResolveError::TooManyPaths { ty: ty.to_owned() });
            }

            absolute.push_str(&ty[copied..start]);
            absolute.push_str("::");

            if local & (1 << index) != 0 {
                absolute.push_str(crate_name);
                absolute.push_str("::");
            }

            absolute.push_str(&ty[start..end]);
            copied = end;
            index += 1;
        }

        absolute.push_str(&ty[copied..]);

        Ok(Self(absolute))
    }
}

impl Display for TypePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests;
