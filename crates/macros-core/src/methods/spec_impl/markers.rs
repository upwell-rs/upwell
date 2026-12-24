//! The markers of an inherent block, which a trait impl cannot carry.

use syn::{Attribute, ImplItem, ItemImpl};

use crate::errors::combine_errors;
use crate::methods::factory::FactoryMarker;

/// Removes every method with a marker of an inherent block (`#[init]`, a transition recipe or
/// `#[hook]`) from `item`, and returns an error that points at each marker.
///
/// Such a method is no item of the spec, so it would only add a second error at the same place.
pub(super) fn take_misplaced(item: &mut ItemImpl) -> Option<syn::Error> {
    let mut errors = Vec::new();

    item.items.retain(|impl_item| {
        let ImplItem::Fn(method) = impl_item else {
            return true;
        };
        let found = errors.len();

        errors.extend(
            method
                .attrs
                .iter()
                .filter(|attr| is_marker(attr))
                .map(misplaced),
        );

        errors.len() == found
    });

    combine_errors(errors)
}

fn is_marker(attr: &Attribute) -> bool {
    attr.path().is_ident("hook") || FactoryMarker::of(attr).is_some()
}

fn misplaced(marker: &Attribute) -> syn::Error {
    let name = marker
        .path()
        .get_ident()
        .map(ToString::to_string)
        .unwrap_or_default();

    syn::Error::new_spanned(
        marker,
        format!(
            "a spec impl holds only the methods of the spec; move the `#[{name}]` method to an \
             inherent impl block"
        ),
    )
}
