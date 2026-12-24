//! The link-time storage of the catalog on both registration backends, and its accessors.

use upwell_core::{CatalogEntry, DescriptorFor, RegistryFor, UpwellDescriptor, type_id_of};

/// The `linkme` half of the catalog. [`register!`](super::register) fills it unless the build
/// selects the `inventory` backend.
#[linkme::distributed_slice]
pub static CATALOG: [CatalogEntry];

/// The owner of the `inventory` half of the catalog, the collection of
/// `DescriptorFor<Catalog, CatalogEntry>`.
///
/// The owner is a type of this crate, so a crate that registers an entry implements nothing and
/// the orphan rule never applies to it.
#[derive(Clone, Copy, Debug)]
pub struct Catalog;

impl RegistryFor<CatalogEntry> for Catalog {
    fn registry() -> &'static inventory::Registry {
        static REGISTRY: inventory::Registry = inventory::Registry::new();

        &REGISTRY
    }
}

/// Returns every entry of the catalog, in no particular order.
///
/// Reads both backends, so an entry is found whichever of them its crate registered it with.
pub fn entries() -> impl Iterator<Item = &'static CatalogEntry> {
    let submitted = inventory::iter::<DescriptorFor<Catalog, CatalogEntry>>;

    CATALOG
        .iter()
        .chain(submitted.into_iter().map(AsRef::as_ref))
}

/// Returns every entry that describes `T`, in no particular order.
pub fn of<T: ?Sized + 'static>() -> impl Iterator<Item = &'static CatalogEntry> {
    let subject = type_id_of::<T>();

    entries().filter(move |entry| entry.subject.type_id == subject)
}

/// Returns every descriptor of kind `D` that describes `T`, in no particular order.
pub fn lookup<T: ?Sized + 'static, D: UpwellDescriptor>() -> impl Iterator<Item = &'static D> {
    of::<T>().filter_map(CatalogEntry::downcast)
}
