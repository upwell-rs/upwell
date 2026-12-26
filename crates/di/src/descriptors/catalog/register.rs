//! The macros that add an entry to the catalog through the backend the build selects.

/// Registers a descriptor in the catalog, as one entry per call.
///
/// `subject` is the type the descriptor describes and `descriptor` a `&'static` reference to a
/// value of any type that implements [`UpwellDescriptor`](crate::UpwellDescriptor), whose
/// [`KIND`](crate::UpwellDescriptor::KIND) names the entry's kind. The entry records the call as
/// its contributor. The macro stands where an item can, any number of times in one
/// module, and registers whatever features are on.
///
/// The subject's name is the type as written, as [`stringify!`] prints it: `self::Invoices` is
/// named `self::Invoices` and `Vec<Invoice>` is named `Vec<Invoice>`. Generated entries use the
/// bare type name, so write `subject` that way to share a name with them.
///
/// ```
/// use upwell_di::{UpwellDescriptor, catalog};
///
/// /// A descriptor kind of this crate.
/// #[derive(Clone, Copy)]
/// struct Owner {
///     team: &'static str,
/// }
///
/// impl UpwellDescriptor for Owner {
///     const KIND: &'static str = "billing/owner";
/// }
///
/// /// The type the owner describes.
/// struct Invoices;
///
/// static INVOICES_OWNER: Owner = Owner { team: "billing" };
///
/// catalog::register!(subject = Invoices, descriptor = &INVOICES_OWNER);
///
/// # fn main() {
/// let teams: Vec<_> = catalog::lookup::<Invoices, Owner>()
///     .map(|owner| owner.team)
///     .collect();
///
/// assert_eq!(teams, ["billing"]);
/// # }
/// ```
#[doc(hidden)]
#[macro_export]
macro_rules! __catalog_register {
    (subject = $subject:ty, descriptor = $descriptor:expr $(,)?) => {
        $crate::__catalog_submit! {
            $crate::catalog::CatalogEntry::new(
                $crate::TypeDescriptor::of::<$subject>(::core::stringify!($subject)),
                $descriptor,
            )
            .contributed_at($crate::catalog::Contributor::new(
                $crate::DescriptorSource::caller(),
                ::core::module_path!(),
            ))
        }
    };
}

/// Adds a constant `CatalogEntry` expression to the `inventory` half of the catalog.
#[cfg(any(upwell_hybrid, feature = "hybrid-registry"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __catalog_submit {
    ($entry:expr) => {
        $crate::inventory::submit! {
            $crate::DescriptorFor::<$crate::catalog::Catalog, $crate::catalog::CatalogEntry>::new(
                $entry
            )
        }
    };
}

/// Adds a constant `CatalogEntry` expression to the `linkme` half of the catalog.
#[cfg(not(any(upwell_hybrid, feature = "hybrid-registry")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __catalog_submit {
    ($entry:expr) => {
        const _: () = {
            #[$crate::linkme::distributed_slice($crate::catalog::CATALOG)]
            #[linkme(crate = $crate::linkme)]
            #[allow(unsafe_code)]
            static __UPWELL_CATALOG_ENTRY: $crate::catalog::CatalogEntry = $entry;
        };
    };
}
