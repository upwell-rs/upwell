//! The crate that the compiler's output describes.

/// The crate whose types and records are read from the compiler's output.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledCrate {
    name: String,
    has_namesake: bool,
}

impl CompiledCrate {
    /// A crate by its name in source, such as `shop_app`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            has_namesake: false,
        }
    }

    /// Says that the crate uses another crate of the same name, as a binary uses the library of its
    /// package.
    #[must_use]
    pub fn with_namesake(mut self) -> Self {
        self.has_namesake = true;

        self
    }

    /// The name of the crate in source.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether a printed path that starts with `segment` starts with the crate's namesake.
    ///
    /// The compiler prints the crate's own paths without the name of the crate.
    pub(crate) fn is_namesake(&self, segment: &str) -> bool {
        self.has_namesake && segment == self.name
    }
}
