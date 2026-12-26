//! The client of a spec: the client type, its methods, the accessors of the extended specs'
//! clients and the `CallableWith` impls of the operations' markers.
//!
//! The client `<Trait>Client<C, __UpwellHolder = C>` calls over the transport `C` and holds it as
//! a `__UpwellHolder: Borrow<C>`. `new` takes the transport itself, so that a call to it leaves
//! neither type open; an accessor gives a client that borrows the transport, with `&C` as the
//! holder.
//!
//! The methods come from [`crate::client`], which assembles every generated client. All items are
//! emitted beside the trait, where the types and paths of the operations resolve, and are compiled
//! only with the `client` feature of the spec crate.

use proc_macro2::TokenStream;
use quote::{ToTokens as _, format_ident, quote};
use syn::ext::IdentExt as _;
use syn::parse::{ParseStream, Parser as _};
use syn::{Attribute, Ident, Item, ItemTrait, Path};

use crate::client::{
    ClientForm, ClientMethod, HOLDER_PARAM, client_ident, client_method_bounds, client_methods,
};

use super::accessors::{ClientSurface, HOLDER_CONSTRUCTOR};
use super::features::SpecFeature;
use super::operation::ClaimedOp;
use super::ops::ModuleNames;
use super::{ParseSpecMethod, SpecContext};

#[cfg(test)]
mod tests;

/// The client items emitted beside the spec trait `item`: the client type `<Trait>Client<C>` with
/// a method per operation the protocol gave one and an accessor per spec of `extends`, the
/// protocol's own client items and a `CallableWith` impl for the marker of each such operation.
///
/// Every item repeats the trait's `#[cfg]` attributes and is compiled only with the `client`
/// feature.
///
/// # Errors
///
/// When an operation's client method has the name of a method every client has or of an accessor,
/// when a path of `extends` gives no accessor of its own, or when the protocol's client tokens do
/// not parse.
pub(super) fn items<Ext: ParseSpecMethod>(
    item: &ItemTrait,
    names: &ModuleNames<'_>,
    extends: &[Path],
    ops: &[ClaimedOp],
    ext: &Ext,
    cx: &SpecContext,
) -> syn::Result<TokenStream> {
    let ident = client_ident(&cx.trait_ident);
    let surface = ClientSurface::new(extends)?;
    let methods = ops
        .iter()
        .filter_map(|op| client_method(op, &surface).transpose())
        .collect::<syn::Result<Vec<_>>>()?;
    let client = client_type(&ident, item, cx);
    let accessors = surface.accessor_impls(&ident);
    let method_impl =
        client_methods(&ident, &methods, ClientForm::Holder, &cx.paths).map(|method_impl| {
            quote! {
                #[allow(dead_code)]
                #method_impl
            }
        });
    let extra = ext.extra_client_tokens(cx, &ident, &methods);
    let callable = ops
        .iter()
        .zip(&names.markers)
        .filter_map(|(op, marker)| callable_impl(op, marker, cx));
    let gate = SpecFeature::Client.gate(item.ident.span());

    gated(
        quote!(#client #accessors #method_impl #extra #(#callable)*),
        &gate,
        &names.spec_cfgs,
    )
}

/// Puts the trait's `#[cfg]` attributes `cfgs` and the feature gate `gate` on every item of
/// `tokens`.
fn gated(tokens: TokenStream, gate: &Attribute, cfgs: &[Attribute]) -> syn::Result<TokenStream> {
    let items = parse_items
        .parse2(tokens)?
        .into_iter()
        .map(|item| quote!(#(#cfgs)* #gate #item));

    Ok(quote!(#(#items)*))
}

/// Parses items up to the end of `input`.
fn parse_items(input: ParseStream) -> syn::Result<Vec<Item>> {
    let mut items = Vec::new();

    while !input.is_empty() {
        items.push(input.parse()?);
    }

    Ok(items)
}

/// The protocol's client method of `op`, if it has one, with the operation's docs and `#[cfg]`
/// attributes before the attributes the protocol gave it.
fn client_method(op: &ClaimedOp, surface: &ClientSurface) -> syn::Result<Option<ClientMethod>> {
    let Some(mut method) = op.op.client.clone() else {
        return Ok(None);
    };
    let inherited = op.docs.iter().chain(&op.cfgs).map(|a| a.to_token_stream());

    surface.check_operation(&op.sig.ident, &method.ident)?;
    method.attrs.splice(..0, inherited);

    Ok(Some(method))
}

/// The client type `ident` over a transport `C`, documented as the trait is, with its constructors
/// and its accessor of the transport.
fn client_type(ident: &Ident, item: &ItemTrait, cx: &SpecContext) -> TokenStream {
    let vis = &item.vis;
    let docs = &cx.docs;
    let summary = format!(
        " The client of the spec `{}`, over the transport `C`.",
        cx.trait_ident.unraw()
    );
    let separator = (!docs.is_empty()).then(|| quote!(#[doc = ""]));
    let holder_impl = ClientForm::Holder.impl_header(ident);
    let constructor = format_ident!("{HOLDER_CONSTRUCTOR}");
    let holder = format_ident!("{HOLDER_PARAM}");

    quote! {
        #[doc = #summary]
        #separator
        #(#docs)*
        #[allow(dead_code)]
        #vis struct #ident<C, #holder = C>(#holder, ::core::marker::PhantomData<fn() -> C>);

        #[allow(dead_code)]
        impl<C> #ident<C> {
            #[doc = " A client that calls the operations over `transport`."]
            pub fn new(transport: C) -> Self {
                Self::#constructor(transport)
            }
        }

        #[allow(dead_code)]
        #holder_impl {
            #[doc(hidden)]
            pub fn #constructor(holder: #holder) -> Self {
                Self(holder, ::core::marker::PhantomData)
            }

            #[doc = " The transport the operations are called over."]
            pub fn transport(&self) -> &C {
                <#holder as ::core::borrow::Borrow<C>>::borrow(&self.0)
            }
        }
    }
}

/// The impl that says which transports can carry `op`: those its client method accepts. There is
/// none without a client method.
fn callable_impl(op: &ClaimedOp, marker: &Ident, cx: &SpecContext) -> Option<TokenStream> {
    let client = op.op.client.as_ref()?;
    let module = &cx.module;
    let callable_with = cx.paths.core("spec::CallableWith");
    let bounds = client_method_bounds(client, &cx.paths);
    let cfgs = &op.cfgs;

    Some(quote! {
        #(#cfgs)*
        impl<C> #callable_with<C> for #module::#marker
        where
            #bounds,
        {
        }
    })
}
