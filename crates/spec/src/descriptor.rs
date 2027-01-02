//! The static descriptions of an operation and of a spec.

use crate::__private::message::same;
use crate::Shape;

#[cfg(test)]
pub(crate) mod tests;

/// The static description of one operation of a spec.
///
/// Build it with [`OpDescriptor::new`].
///
/// Two descriptors are equal when their name and shape are, whatever specs they are from: an
/// operation is identified by its spec and its name together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OpDescriptor {
    /// The operation's name.
    pub name: &'static str,
    /// The operation's call shape.
    pub shape: Shape,
}

impl OpDescriptor {
    /// Builds an operation descriptor. Generated code calls this, and so does a descriptor
    /// written by hand.
    #[must_use]
    pub const fn new(name: &'static str, shape: Shape) -> Self {
        Self { name, shape }
    }
}

/// The static description of a spec: its identity, the crate and protocol that define it, its
/// operations and the specs it extends.
///
/// A generic spec has one for all its uses, since it describes the shape: `Crud<User>` and
/// `Crud<Order>` share it, and their implementations are told apart by their
/// [address](crate::SpecInstance::ADDRESS).
///
/// A spec is identified by its [`id`](Self::id) and [`version`](Self::version), so two descriptors
/// are equal when both are, whatever else they hold.
#[derive(Debug)]
#[non_exhaustive]
pub struct SpecDescriptor {
    /// The spec's identifier, which is also the address of an implementation that has none of its
    /// own.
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
    /// Starts the descriptor of the spec `id`. Generated code calls this and the setters, and so
    /// does a descriptor written by hand.
    ///
    /// The version is `"1"` and the name is `id`. The protocol, the crate name and the crate
    /// version are empty, and there are no operations and no extended specs.
    ///
    /// ```
    /// use upwell_spec::{OpDescriptor, Shape, SpecDescriptor};
    ///
    /// static HEALTH: SpecDescriptor = SpecDescriptor::new("health")
    ///     .protocol("rpc")
    ///     .ops(&[OpDescriptor::new("check", Shape::Unary)]);
    ///
    /// assert_eq!(HEALTH.name, "health");
    /// ```
    #[must_use]
    pub const fn new(id: &'static str) -> Self {
        Self {
            id,
            version: "1",
            name: id,
            protocol: "",
            crate_name: "",
            crate_version: "",
            ops: &[],
            extends: &[],
        }
    }

    /// Sets the spec's version.
    #[must_use]
    pub const fn version(mut self, version: &'static str) -> Self {
        self.version = version;
        self
    }

    /// Sets the spec's name.
    #[must_use]
    pub const fn name(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    /// Sets the name of the protocol the spec is written for.
    #[must_use]
    pub const fn protocol(mut self, protocol: &'static str) -> Self {
        self.protocol = protocol;
        self
    }

    /// Sets the name and version of the crate that defines the spec.
    #[must_use]
    pub const fn defined_in(
        mut self,
        crate_name: &'static str,
        crate_version: &'static str,
    ) -> Self {
        self.crate_name = crate_name;
        self.crate_version = crate_version;
        self
    }

    /// Sets the spec's own operations.
    #[must_use]
    pub const fn ops(mut self, ops: &'static [OpDescriptor]) -> Self {
        self.ops = ops;
        self
    }

    /// Sets the specs this spec extends.
    #[must_use]
    pub const fn extends(mut self, extends: &'static [&'static SpecDescriptor]) -> Self {
        self.extends = extends;
        self
    }

    /// Whether `self` and `other` describe one spec: they share their protocol, id, version, crate
    /// name and name. Two traits of one name in one crate at one id therefore count as one, at one
    /// version.
    ///
    /// It asks more than their equality, which is by id and version, so that two unrelated specs
    /// with both are told apart. The version of the defining crate, the operations and the extended
    /// specs are not compared. It can be called in a constant.
    ///
    /// ```
    /// use upwell_spec::SpecDescriptor;
    ///
    /// const RPC: SpecDescriptor = SpecDescriptor::new("health").protocol("rpc");
    /// const HTTP: SpecDescriptor = SpecDescriptor::new("health").protocol("http");
    ///
    /// assert_eq!(RPC, HTTP);
    /// assert!(!RPC.is_same_spec(&HTTP));
    /// ```
    #[must_use]
    pub const fn is_same_spec(&self, other: &SpecDescriptor) -> bool {
        same(self.id, other.id)
            && same(self.version, other.version)
            && same(self.protocol, other.protocol)
            && same(self.crate_name, other.crate_name)
            && same(self.name, other.name)
    }
}

impl PartialEq for SpecDescriptor {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.version == other.version
    }
}

impl Eq for SpecDescriptor {}
