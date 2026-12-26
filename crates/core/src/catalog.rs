//! The descriptor catalog: one erased list of every descriptor kind.
//!
//! A [`CatalogEntry`] names the type a descriptor describes, the kind of the descriptor and the
//! descriptor itself, so tooling can list all descriptors of a type without knowing their kinds.
//! This module holds the vocabulary only; the registry that collects entries lives in
//! `upwell-di`.

use std::any::{Any, TypeId};
use std::fmt;

use crate::descriptor::UpwellDescriptor;
use crate::source::ItemSource;
use crate::types::{TypeDescriptor, type_id_of};

/// The kind of a catalogued descriptor: the Rust type of the descriptor and a readable name.
/// Build it with [`DescriptorKind::of`].
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct DescriptorKind {
    /// The name tooling shows for the kind.
    pub name: &'static str,
    /// The [`TypeId`] of the descriptor type, not of the type it describes.
    pub type_id: TypeId,
}

impl DescriptorKind {
    /// Constructs the kind of the descriptor type `D`.
    pub const fn of<D: UpwellDescriptor>(name: &'static str) -> Self {
        Self {
            name,
            type_id: type_id_of::<D>(),
        }
    }
}

/// A descriptor whose kind has been erased.
///
/// Implemented for every [`UpwellDescriptor`].
pub trait ErasedDescriptor: Send + Sync + 'static {
    /// Returns the descriptor as [`Any`], to recover its concrete type.
    fn as_any(&self) -> &dyn Any;
}

impl<D: UpwellDescriptor> ErasedDescriptor for D {
    #[inline]
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// One registration in the descriptor catalog.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct CatalogEntry {
    /// The type the descriptor describes.
    pub subject: TypeDescriptor,
    /// The kind of the descriptor.
    pub kind: DescriptorKind,
    /// The descriptor itself; recover its type with [`CatalogEntry::downcast`].
    pub descriptor: &'static dyn ErasedDescriptor,
    /// Where the entry was written, when the registration recorded it.
    pub contributor: Option<ItemSource>,
}

impl CatalogEntry {
    /// Constructs an entry that describes `subject` with `descriptor`, a descriptor of the kind
    /// named `kind`.
    ///
    /// Safe to use in `static` initializers.
    pub const fn new<D: UpwellDescriptor>(
        subject: TypeDescriptor,
        kind: &'static str,
        descriptor: &'static D,
    ) -> Self {
        Self {
            subject,
            kind: DescriptorKind::of::<D>(kind),
            descriptor,
            contributor: None,
        }
    }

    /// Records where the entry was written.
    #[must_use]
    pub const fn contributed_at(self, source: ItemSource) -> Self {
        Self {
            contributor: Some(source),
            ..self
        }
    }

    /// Returns the descriptor when it is a `D`, and `None` for any other kind.
    pub fn downcast<D: UpwellDescriptor>(&self) -> Option<&'static D> {
        let descriptor: &'static dyn ErasedDescriptor = self.descriptor;

        descriptor.as_any().downcast_ref()
    }
}

impl fmt::Debug for CatalogEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CatalogEntry")
            .field("subject", &self.subject)
            .field("kind", &self.kind)
            .field("contributor", &self.contributor)
            .finish_non_exhaustive()
    }
}

impl UpwellDescriptor for CatalogEntry {}

#[cfg(test)]
mod tests;
