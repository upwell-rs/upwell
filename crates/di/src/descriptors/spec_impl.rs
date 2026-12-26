//! The descriptor of one implementation of a service spec.

use upwell_core::{ItemSource, TypeDescriptor, UpwellDescriptor};
use upwell_spec::SpecDescriptor;

#[cfg(test)]
mod tests;

/// Describes that a type implements a service spec.
///
/// An implementation is of one use of a spec, such as `Crud<User>`, and has the address its `impl`
/// block gives with the key of its protocol, or the spec's id. A type may have several, for several
/// specs or for several uses of a generic one, whose [`spec`](Self::spec) is then the same.
///
/// The impl-block macro of a protocol catalogues one per `impl Spec for T` block, with `T` as the
/// subject, so [`catalog::lookup`](crate::catalog::lookup) gives the specs a type implements.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct SpecImplDescriptor {
    /// The spec that is implemented.
    pub spec: &'static SpecDescriptor,
    /// The type that implements it.
    pub subject: TypeDescriptor,
    /// The address the implementation is registered under, which its protocol and its generated
    /// client read. The framework does not interpret it.
    pub address: &'static str,
    /// Where the `impl` block is written, when the registration recorded it.
    pub source: Option<ItemSource>,
}

impl SpecImplDescriptor {
    /// Describes that `subject` implements `spec`. The address is the spec's id.
    ///
    /// Safe to use in `static` initializers.
    ///
    /// ```
    /// use upwell_di::{SpecImplDescriptor, TypeDescriptor, catalog};
    /// use upwell_spec::SpecDescriptor;
    ///
    /// /// The type that implements the spec.
    /// struct Ledger;
    ///
    /// static LEDGER_API: SpecDescriptor = SpecDescriptor::new("ledger");
    /// static LEDGER: SpecImplDescriptor =
    ///     SpecImplDescriptor::new(&LEDGER_API, TypeDescriptor::of::<Ledger>("Ledger"));
    ///
    /// catalog::register!(subject = Ledger, descriptor = &LEDGER);
    ///
    /// # fn main() {
    /// let specs: Vec<_> = catalog::lookup::<Ledger, SpecImplDescriptor>()
    ///     .map(|implementation| implementation.spec.id)
    ///     .collect();
    ///
    /// assert_eq!(specs, ["ledger"]);
    /// # }
    /// ```
    #[must_use]
    pub const fn new(spec: &'static SpecDescriptor, subject: TypeDescriptor) -> Self {
        Self {
            spec,
            subject,
            address: spec.id,
            source: None,
        }
    }

    /// Sets the address the implementation is registered under.
    #[must_use]
    pub const fn with_address(mut self, address: &'static str) -> Self {
        self.address = address;
        self
    }

    /// Records where the `impl` block is written.
    #[must_use]
    pub const fn with_source(mut self, source: ItemSource) -> Self {
        self.source = Some(source);
        self
    }
}

impl UpwellDescriptor for SpecImplDescriptor {
    const KIND: &'static str = "spec_impl";
}
