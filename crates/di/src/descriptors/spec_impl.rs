//! The descriptor of one implementation of a service spec.

use upwell_core::{ItemSource, TypeDescriptor, UpwellDescriptor};
use upwell_spec::SpecDescriptor;

#[cfg(test)]
mod tests;

/// Describes that a type implements a service spec.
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
    /// Where the `impl` block is written, when the registration recorded it.
    pub source: Option<ItemSource>,
}

impl SpecImplDescriptor {
    /// Describes that `subject` implements `spec`.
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
            source: None,
        }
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
