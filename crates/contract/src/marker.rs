//! Names of the generated functions that carry a type to the compiler's output.

use std::fmt::{self, Display};

use serde::{Deserialize, Serialize};

const TYPE_PREFIX: &str = "__upwell_type_";

/// Starts a marker without a function. A function's name has no space.
const UNNAMEABLE_PREFIX: &str = "__upwell_type_ ";

/// The name of a generated function whose parameter has one type of an operation.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Marker(String);

impl Marker {
    /// Names a marker after the parts that make it unique in its crate, such as the source
    /// position of the handler block, the service, the operation and the place of the type.
    ///
    /// The name is a valid Rust identifier, and different parts give different names.
    #[must_use]
    pub fn new<'a>(parts: impl IntoIterator<Item = &'a str>) -> Self {
        Self(function_name(TYPE_PREFIX, parts))
    }

    /// Stands for a type that cannot be named outside its method, such as `impl Trait`.
    ///
    /// It has no function. The service gets no contract, and the problem names `ty`.
    #[must_use]
    pub fn unnameable(ty: &str) -> Self {
        let ty: String = ty
            .chars()
            .map(|character| if character == '"' { '\'' } else { character })
            .collect();

        Self(format!("{UNNAMEABLE_PREFIX}{ty}"))
    }

    /// The type that cannot be named.
    pub(crate) fn unnameable_type(&self) -> Option<&str> {
        self.0.strip_prefix(UNNAMEABLE_PREFIX)
    }

    /// The function name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The marker that a function name stands for, if it is one.
    pub(crate) fn from_function(name: &str) -> Option<Self> {
        name.starts_with(TYPE_PREFIX).then(|| Self(name.to_owned()))
    }
}

/// Joins `parts` into an identifier. Different parts give different names.
pub(crate) fn function_name<'a>(prefix: &str, parts: impl IntoIterator<Item = &'a str>) -> String {
    use std::fmt::Write;

    let mut name = String::from(prefix);

    for part in parts {
        for character in part.chars() {
            if character.is_ascii_alphanumeric() {
                name.push(character);
            } else {
                write!(name, "_{:x}_", u32::from(character))
                    .expect("writing to a string does not fail");
            }
        }

        name.push_str("__");
    }

    name
}

impl Display for Marker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests;
