//! The registration of an implementation: the protocol's own items and the catalog entry.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::spanned::Spanned as _;
use syn::{File, ItemImpl, Path};

use crate::attr::attrs_named;
use crate::catalog::Catalogued;
use crate::methods::self_ty_ident;
use crate::paths::Paths;
use crate::source::item_source;
use crate::spec::SPEC_CONST;

/// The items that register the impl `item` of the trait `spec`: `register`, the protocol's own, and
/// the catalog entry. They stand in a block that has the `#[cfg]` attributes of `item`.
///
/// They reach the spec only as `<T as Spec>::..`, so they follow the path the block was written
/// with.
///
/// # Errors
///
/// When the type has no name, or the protocol's registration is not a sequence of items.
pub(super) fn items(
    spec: &Path,
    item: &ItemImpl,
    register: TokenStream,
    paths: &Paths,
) -> syn::Result<TokenStream> {
    let cfgs = attrs_named(&item.attrs, "cfg");
    let entry = catalog_items(spec, item, paths)?;
    let register: File = syn::parse2(register)?;

    Ok(quote! {
        #(#cfgs)*
        const _: () = {
            #register

            #entry
        };
    })
}

/// The `SpecImplDescriptor` of the block and its catalog entry, or no tokens without the
/// `tooling` feature.
fn catalog_items(spec: &Path, item: &ItemImpl, paths: &Paths) -> syn::Result<TokenStream> {
    let subject = item.self_ty.to_token_stream();
    let name = self_ty_ident(&item.self_ty)?.to_string();
    let descriptor_ty = paths.core("SpecImplDescriptor");
    let type_descriptor = paths.core("TypeDescriptor");
    let source = item_source(subject.span(), &name, paths);
    let spec_const = format_ident!("{SPEC_CONST}", span = spec.span());
    let literal = quote! {
        #descriptor_ty::new(
            <#subject as #spec>::#spec_const,
            #type_descriptor::of::<#subject>(#name),
        )
        .with_source(#source)
    };
    let catalogued = Catalogued::new(
        &subject,
        &name,
        subject.span(),
        &format_ident!("__UPWELL_SPEC_IMPL"),
        &descriptor_ty,
        literal,
        paths,
    );

    Ok(catalogued.items)
}
