use crate::Shape;

#[cfg(test)]
mod tests;

/// The static description of one operation of a spec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpDescriptor {
    /// The operation's name.
    pub name: &'static str,
    /// The operation's call shape.
    pub shape: Shape,
}

impl OpDescriptor {
    /// Builds an operation descriptor. Generated code calls this.
    #[doc(hidden)]
    pub const fn new(name: &'static str, shape: Shape) -> Self {
        Self { name, shape }
    }
}

/// The static description of a spec: its identity, the crate and protocol that define it, its
/// operations and the specs it extends.
#[derive(Debug)]
#[non_exhaustive]
pub struct SpecDescriptor {
    /// The spec's identifier.
    pub id: &'static str,
    /// The spec's version.
    pub version: &'static str,
    /// The spec's name.
    pub name: &'static str,
    /// The name of the protocol the spec is written for.
    pub protocol: &'static str,
    /// The name of the crate that defines the spec.
    pub crate_name: &'static str,
    /// The version of the crate that defines the spec.
    pub crate_version: &'static str,
    /// The spec's own operations.
    pub ops: &'static [OpDescriptor],
    /// The specs this spec extends.
    pub extends: &'static [&'static SpecDescriptor],
}

impl SpecDescriptor {
    /// Builds a spec descriptor from its fields in declaration order. Generated code calls this.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        id: &'static str,
        version: &'static str,
        name: &'static str,
        protocol: &'static str,
        crate_name: &'static str,
        crate_version: &'static str,
        ops: &'static [OpDescriptor],
        extends: &'static [&'static SpecDescriptor],
    ) -> Self {
        Self {
            id,
            version,
            name,
            protocol,
            crate_name,
            crate_version,
            ops,
            extends,
        }
    }
}
