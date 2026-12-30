//! Types as a client can write them.

use std::fmt::{self, Display};

use serde::{Deserialize, Serialize};

use crate::scan::MAX_PATHS;
use crate::{ResolveError, scan};

/// A type with an absolute path for every name in it, such as `::shop::Page<::shop::Order>`.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct TypePath(String);

impl TypePath {
    /// Wraps a type that already has absolute paths.
    #[must_use]
    pub fn new(ty: impl Into<String>) -> Self {
        Self(ty.into())
    }

    /// The type as Rust source.
    #[must_use]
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
        let mut absolute = String::new();
        let mut copied = 0;
        let mut index = 0;

        if !is_nameable(ty) {
            return Err(ResolveError::Unnameable { ty: ty.to_owned() });
        }

        while let Some((start, end)) = scan::next_path(ty.as_bytes(), copied) {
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

/// Whether source code can write the type. It cannot write `impl Trait` or a closure, which the
/// compiler prints as `{closure@src/lib.rs:1:1: 1:3}`.
fn is_nameable(ty: &str) -> bool {
    let bytes = ty.as_bytes();
    let is_opaque = ty.split([' ', '<', '(']).any(|word| word == "impl");
    let mut position = 0;

    while position < bytes.len() {
        let literal = scan::literal_end(bytes, position);

        if literal == position && matches!(bytes[position], b'{' | b'@') {
            return false;
        }

        position = literal.max(position + 1);
    }

    !is_opaque
}

impl Display for TypePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests;
