//! The descriptor catalog: every catalogued descriptor of a program, whatever its kind.
//!
//! An entry names the type it describes, the kind of the descriptor and the descriptor itself.
//! [`register!`] adds an entry at link time, for the framework's kinds and for the kinds of any
//! other crate alike. [`entries`], [`of`] and [`lookup`] read the catalog. They scan it on every
//! call, so they are meant for tooling and not for a dispatch path.

mod register;
mod registry;

pub use registry::{CATALOG, Catalog, entries, lookup, of};
pub use upwell_core::{CatalogEntry, DescriptorKind, ErasedDescriptor};

#[doc(inline)]
pub use crate::__catalog_register as register;
#[doc(hidden)]
pub use crate::__catalog_submit as __submit;

#[cfg(test)]
mod tests;
