use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};

use super::{Catalogued, catalog_entry};
use crate::paths::Paths;

/// The entry of a component header, emitted against `paths`.
fn component_entry(paths: &Paths) -> TokenStream {
    catalog_entry(
        &quote!(self::Users),
        "Users",
        &quote!(&HEADER),
        Span::call_site(),
        paths,
    )
}

#[cfg(feature = "tooling")]
#[test]
fn an_entry_is_submitted_through_the_core_root() {
    let paths = Paths::upwell().with_core(syn::parse_quote!(::fork));
    let expected = quote! {
        ::fork::catalog::__submit! {
            ::fork::catalog::CatalogEntry::new(
                ::fork::TypeDescriptor::of::<self::Users>("Users"),
                &HEADER,
            )
            .contributed_at(::fork::catalog::Contributor::new(
                ::fork::DescriptorSource::new(::core::file!(), ::core::line!(), ::core::column!()),
                ::core::module_path!()
            ))
        }

        const _: () = ::core::assert!(
            ::fork::catalog::GENERATED,
            "this macro adds descriptor catalog entries: enable the `tooling` feature of `upwell` \
             or `upwell-app`",
        );
    };

    assert_eq!(component_entry(&paths).to_string(), expected.to_string());
}

#[cfg(not(feature = "tooling"))]
#[test]
fn no_entry_is_emitted_without_tooling() {
    assert!(component_entry(&Paths::upwell()).is_empty());
}

/// A catalogued hook literal.
fn catalogued_hook() -> Catalogued {
    let descriptor_ty = syn::parse_quote!(::upwell::HookDescriptor);

    Catalogued::new(
        &quote!(Users),
        "Users",
        Span::call_site(),
        &format_ident!("HOOK"),
        &descriptor_ty,
        quote!(::upwell::HookDescriptor::new()),
        &Paths::upwell(),
    )
}

#[cfg(feature = "tooling")]
#[test]
fn a_literal_is_named_once_for_the_registration_and_the_entry() {
    let catalogued = catalogued_hook();
    let entry = catalog_entry(
        &quote!(Users),
        "Users",
        &quote!(&HOOK),
        Span::call_site(),
        &Paths::upwell(),
    );
    let expected = quote! {
        const HOOK: ::upwell::HookDescriptor = ::upwell::HookDescriptor::new();

        #entry
    };

    assert_eq!(catalogued.descriptor.to_string(), "HOOK");
    assert_eq!(catalogued.items.to_string(), expected.to_string());
}

#[cfg(not(feature = "tooling"))]
#[test]
fn the_registration_keeps_the_literal_without_tooling() {
    let catalogued = catalogued_hook();
    let literal = quote!(::upwell::HookDescriptor::new());

    assert_eq!(catalogued.descriptor.to_string(), literal.to_string());
    assert!(catalogued.items.is_empty());
}
