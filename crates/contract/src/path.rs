//! Types as a client can write them.

use std::fmt::{self, Display};
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::scan::MAX_PATHS;
use crate::{CompiledCrate, ResolveError, scan};

/// A type with an absolute path for every name in it, such as `::shop::Page<::shop::Order>`.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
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
    /// The compiler starts a path with the crate, or with a module of `compiled` for a type of the
    /// crate it compiles. `local` tells the two apart.
    pub(crate) fn from_compiler(
        ty: &str,
        compiled: &CompiledCrate,
        local: LocalPaths,
    ) -> Result<Self, ResolveError> {
        let mut absolute = String::new();
        let mut copied = 0;
        let mut index = 0;

        if !is_nameable(ty) {
            return Err(ResolveError::Unnameable { ty: ty.to_owned() });
        }

        while let Some(Range { start, end }) = scan::next_path(ty.as_bytes(), copied) {
            if index == MAX_PATHS {
                return Err(ResolveError::TooManyPaths { ty: ty.to_owned() });
            }

            let segment = &ty[start..end];
            let is_namesake = compiled.is_namesake(segment) && ty[end..].starts_with("::");

            absolute.push_str(&ty[copied..start]);
            absolute.push_str("::");

            if local.contains(index) && !is_namesake {
                absolute.push_str(compiled.name());
                absolute.push_str("::");
            }

            absolute.push_str(segment);
            copied = end;
            index += 1;
        }

        absolute.push_str(&ty[copied..]);

        Ok(Self(absolute))
    }
}

/// Which paths of a type belong to the crate that has the type, from
/// [`local_paths`](crate::local_paths).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LocalPaths(usize);

impl LocalPaths {
    pub(crate) const fn new(bits: usize) -> Self {
        Self(bits)
    }

    /// Whether the path at `index` belongs to the crate.
    const fn contains(self, index: u32) -> bool {
        self.0 & (1 << index) != 0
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
