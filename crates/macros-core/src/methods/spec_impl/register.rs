//! The registration of an implementation: the checks of its spec, the protocol's own items and the
//! catalog entry.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::spanned::Spanned as _;
use syn::{File, Ident, ItemImpl, Path};

use crate::attr::attrs_named;
use crate::catalog::Catalogued;
use crate::methods::self_ty_ident;
use crate::paths::Paths;
use crate::source::item_source;

use super::check::{operation_checks, spec_checks};
use super::classify::ContextMethod;
use super::{SpecImplProtocol, address_const_ident};

/// The items that register the impl `item` of the trait `spec` with `protocol`: the checks of the
/// spec and of the methods with context parameters, which `methods` describes, the constant with the
/// implementation's address, the protocol's own items and the catalog entry. They stand in a block that has the
/// `#[cfg]` attributes of `item`, and allows the use of a deprecated spec.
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
    methods: &[Option<ContextMethod>],
    protocol: &SpecImplProtocol,
    paths: &Paths,
) -> syn::Result<TokenStream> {
    let cfgs = attrs_named(&item.attrs, "cfg");
    let checks = spec_checks(spec, &item.self_ty, &protocol.name, paths);
    let entry = catalog_items(&checks.descriptor, item, paths)?;
    let register: File = syn::parse2(protocol.register.clone())?;
    let operations = operation_checks(spec, &checks.descriptor, item, methods, paths);
    let address = address_const(&checks.descriptor, protocol);
    let checks = checks.items;

    Ok(quote! {
        #(#cfgs)*
        #[allow(deprecated)]
        const _: () = {
            #checks
            #operations
            #address

            #register

            #entry
        };
    })
}

/// The constant with the address of the implementation: the one of `protocol`, or the id of the spec
/// whose descriptor is in the constant `spec`. A protocol need not use it.
fn address_const(spec: &Ident, protocol: &SpecImplProtocol) -> TokenStream {
    let ident = address_const_ident();
    let address = protocol
        .address
        .as_ref()
        .map_or_else(|| quote!(#spec.id), ToTokens::to_token_stream);

    quote! {
        #[allow(dead_code)]
        const #ident: &'static str = #address;
    }
}

/// The `SpecImplDescriptor` of the block, whose spec has the descriptor in the constant `spec`, and
/// its catalog entry, or no tokens without the `tooling` feature.
fn catalog_items(spec: &Ident, item: &ItemImpl, paths: &Paths) -> syn::Result<TokenStream> {
    let subject = item.self_ty.to_token_stream();
    let name = self_ty_ident(&item.self_ty)?.to_string();
    let descriptor_ty = paths.core("SpecImplDescriptor");
    let type_descriptor = paths.core("TypeDescriptor");
    let address = address_const_ident();
    let source = item_source(subject.span(), &name, paths);
    let literal = quote! {
        #descriptor_ty::new(
            #spec,
            #type_descriptor::of::<#subject>(#name),
        )
        .with_address(#address)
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
