//! The descriptor catalog: every catalogued descriptor of a program, whatever its kind.
//!
//! An entry names the type it describes, the kind of the descriptor, the descriptor itself and the
//! [`Contributor`] that added it. The kind's name is
//! [`UpwellDescriptor::KIND`](crate::UpwellDescriptor::KIND).
//! [`register!`] adds an entry at link time, for the framework's kinds and for the kinds of any
//! other crate alike. [`entries`], [`of`] and [`lookup`] read the catalog. They scan it on every
//! call, so they are meant for tooling and not for a dispatch path.
//!
//! An entry that [`register!`] adds exists in every build. The entries of the framework's macros,
//! for components, factories, hooks and spec implementations, exist only with the `tooling`
//! feature. Without it the catalog does not list them, so a reader that depends on them checks
//! [`GENERATED`] first. A generated entry cannot exist while [`GENERATED`] is `false`: the macros
//! assert it beside each entry, so such a build does not compile.
//!
//! [`missing_extended_impls`] is such a reader: it lists the spec implementations whose type is not
//! registered for a spec they extend, which the compiler cannot see. [`duplicate_spec_impls`] is
//! another: it lists the implementations of one spec that have the same address.

mod duplicates;
mod extended;
mod register;
mod registry;

pub use duplicates::{DuplicateSpecImpl, duplicate_spec_impls};
pub use extended::{MissingExtendedImpl, missing_extended_impls};
pub use registry::{CATALOG, Catalog, entries, lookup, of};
pub use upwell_core::{CatalogEntry, Contributor, DescriptorKind, ErasedDescriptor};

/// Whether this build's catalog holds the entries of the framework's macros, which they add only
/// with the `tooling` feature.
///
/// It is `true` when the `tooling` feature of this crate is on, which the `tooling` features of
/// `upwell` and `upwell-app` turn on. A generated entry cannot exist while this is `false`: turning
/// on the `tooling` feature of a macro crate alone, such as `upwell-macros`, is a build error in
/// every crate whose macros add an entry.
pub const GENERATED: bool = cfg!(feature = "tooling");

#[doc(inline)]
pub use crate::__catalog_register as register;
#[doc(hidden)]
pub use crate::__catalog_submit as __submit;

#[cfg(test)]
mod tests;
