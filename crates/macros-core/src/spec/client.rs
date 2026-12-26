//! The client of a spec: the client type, its methods, the accessors of the extended specs'
//! clients and the `CallableWith` impls of the operations' markers.
//!
//! The client `<Trait>ClientAt<.., I, C, H = C>` has the parameters of the trait first. It calls the
//! implementation `I`, a `SpecInstance`, over the transport `C` and holds that as an `H: Borrow<C>`;
//! the generated names of the three are those of [`crate::client`], which clash with no type or
//! parameter of the user. `<Trait>Client<.., C, H = C>` is an alias of it for the implementation at
//! the spec's own address. It is an alias and not a default of `I`, since a call to
//! `LedgerApiClient::new` infers what it does not write and never reads a default. `new` takes the transport
//! itself, so that a call to it leaves neither type open; an accessor gives a client that borrows
//! the transport, with `&C` as the holder. What else a client offers beside its operations is its
//! impl of `SpecClient`, so that no operation's name is taken by it.
//!
//! The methods come from [`crate::client`], which assembles every generated client. All items are
//! emitted beside the trait, where the types and paths of the operations resolve, and are compiled
//! only with the `client` feature of the spec crate.

use proc_macro2::TokenStream;
use quote::{ToTokens as _, quote};
use syn::ext::IdentExt as _;
use syn::parse::{ParseStream, Parser as _};
use syn::{Attribute, Ident, Item, ItemTrait, Path, parse_quote};

use crate::attr::attrs_named;
use crate::client::{
    ClientForm, ClientMethod, client_ident, client_method_bounds, holder_param, instance_param,
    spec_client_generics, spec_client_ident, spec_client_impl, transport_param, with_holder,
    with_instance, with_transport,
};

use super::accessors::ClientSurface;
use super::features::SpecFeature;
use super::generics::{parameter_names, phantom, unbounded, with_static, without_bounds};
use super::operation::ClaimedOp;
use super::ops::ModuleNames;
use super::{ParseSpecMethod, SpecContext};

#[cfg(test)]
mod tests;

/// The client items emitted beside the spec trait `item`: the client type `<Trait>ClientAt` and its
/// alias `<Trait>Client`, with a method per operation the protocol gave one and an accessor per spec
/// of `extends`, the protocol's own client items and a `CallableWith` impl for the marker of each
/// such operation.
///
/// Every item repeats the trait's `#[cfg]` attributes and is compiled only with the `client`
/// feature.
///
/// # Errors
///
/// When an operation's client method has the name of the client's constructor or of an accessor,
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
    let ident = spec_client_ident(&cx.trait_ident);
    let surface = ClientSurface::new(extends)?;
    let methods = ops
        .iter()
        .filter_map(|op| client_method(op, &surface).transpose())
        .collect::<syn::Result<Vec<_>>>()?;
    let client = client_type(&ident, item, names, cx);
    let alias = own_client(&ident, item, names, cx);
    let accessors = surface.accessor_impls(&ident, cx.generics(), &cx.paths);
    let method_impl = spec_client_impl(&ident, &methods, cx.generics(), &cx.paths);
    let extra = ext.extra_client_tokens(cx, &ident, &methods);
    let callable = ops
        .iter()
        .zip(&names.markers)
        .map(|(op, marker)| callable_impls(op, marker, cx));
    let gate = SpecFeature::Client.gate(item.ident.span());

    gated(
        quote!(#client #alias #accessors #method_impl #extra #(#callable)*),
        &gate,
        &names.spec_cfgs,
    )
}

/// Puts the trait's `#[cfg]` attributes `cfgs` and the feature gate `gate` on every item of
/// `tokens`, and lets it name a deprecated client type or operation. The compiler ignores a lint
/// level on a macro call and warns about it, so there is none.
fn gated(tokens: TokenStream, gate: &Attribute, cfgs: &[Attribute]) -> syn::Result<TokenStream> {
    let items = parse_items.parse2(tokens)?.into_iter().map(|item| {
        let allow = (!matches!(item, Item::Macro(_))).then(|| quote!(#[allow(deprecated)]));

        quote!(#(#cfgs)* #gate #allow #item)
    });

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

/// The protocol's client method of `op`, if it has one, with the operation's docs, `#[cfg]` and
/// `#[deprecated]` attributes before the attributes the protocol gave it.
fn client_method(op: &ClaimedOp, surface: &ClientSurface) -> syn::Result<Option<ClientMethod>> {
    let Some(mut method) = op.op.client.clone() else {
        return Ok(None);
    };
    let inherited = op
        .docs
        .iter()
        .chain(&op.cfgs)
        .chain(&op.deprecated)
        .map(|a| a.to_token_stream());

    surface.check_operation(&op.sig.ident, &method.ident)?;
    method.attrs.splice(..0, inherited);

    Ok(Some(method))
}

/// The client type `ident` over a transport, documented and deprecated as the trait is, with its
/// constructor, its `SpecClient` impl and a `Clone` impl that asks nothing of the transport. None of
/// them asks anything of the parameters of the trait.
///
/// The constructor and `SpecClient::over` fail the build for an instance of another spec than the
/// one of `names`, when they are compiled for that instance.
fn client_type(
    ident: &Ident,
    item: &ItemTrait,
    names: &ModuleNames<'_>,
    cx: &SpecContext,
) -> TokenStream {
    let ModuleNames {
        module, spec_const, ..
    } = names;
    let assert_instance = cx.paths.core("spec::__private::assert_instance");
    let vis = &item.vis;
    let attrs = client_attrs("for the implementation its `SpecInstance` names", item, cx);
    let spec_client = cx.paths.core("spec::SpecClient");
    let spec_instance = cx.paths.core("spec::SpecInstance");
    let borrowed = ClientForm::Holder.transport();
    let instance = instance_param();
    let transport = transport_param();
    let holder = holder_param();
    let unbounded = unbounded(cx.generics());
    let generics = with_instance(&unbounded, parse_quote!(#instance));
    let declared = with_holder(&generics, parse_quote!(#holder = #transport));
    let owning = with_transport(&generics);
    let lending = spec_client_generics(&unbounded, &cx.paths);
    let cloned = with_holder(&generics, parse_quote!(#holder: ::core::clone::Clone));
    let phantom = phantom(&owning);
    let (_, client_args, _) = declared.split_for_impl();
    let (owning_impl, owning_args, _) = owning.split_for_impl();
    let (lending_impl, _, _) = lending.split_for_impl();
    let (clone_impl, _, _) = cloned.split_for_impl();
    let checked = quote! {
        const {
            #assert_instance(<#instance as #spec_instance>::SPEC, &#module::#spec_const)
        }
    };

    quote! {
        #attrs
        #vis struct #ident #declared(#holder, #phantom);

        #[allow(dead_code)]
        impl #owning_impl #ident #owning_args {
            #[doc = " A client that calls the operations over `transport`."]
            pub fn new(transport: #transport) -> Self
            where
                #instance: #spec_instance,
            {
                #checked
                Self(transport, ::core::marker::PhantomData)
            }
        }

        impl #lending_impl #spec_client<#transport> for #ident #client_args {
            type Holder = #holder;

            fn over(holder: #holder) -> Self {
                #checked
                Self(holder, ::core::marker::PhantomData)
            }

            fn transport(&self) -> &#transport {
                #borrowed
            }
        }

        impl #clone_impl ::core::clone::Clone for #ident #client_args {
            fn clone(&self) -> Self {
                Self(
                    <#holder as ::core::clone::Clone>::clone(&self.0),
                    ::core::marker::PhantomData,
                )
            }
        }
    }
}

/// The alias `<Trait>Client` of the client type `ident` for the implementation at the spec's own
/// address, and the `SpecInstance` that stands for that implementation: the type in the module of
/// the spec that its descriptor is written on.
fn own_client(
    ident: &Ident,
    item: &ItemTrait,
    names: &ModuleNames<'_>,
    cx: &SpecContext,
) -> TokenStream {
    let ModuleNames {
        module,
        holder: own,
        spec_const,
        descriptor_ty,
        ..
    } = names;
    let vis = &item.vis;
    let attrs = client_attrs("at the spec's own address", item, cx);
    let alias = client_ident(&cx.trait_ident);
    let spec_instance = cx.paths.core("spec::SpecInstance");
    let transport = transport_param();
    let holder = holder_param();
    let declared = with_holder(
        &without_bounds(cx.generics()),
        parse_quote!(#holder = #transport),
    );
    let arguments = parameter_names(cx.generics());

    quote! {
        impl #spec_instance for #module::#own {
            const SPEC: &'static #descriptor_ty = &#module::#spec_const;
        }

        #attrs
        #vis type #alias #declared =
            #ident<#(#arguments,)* #module::#own, #transport, #holder>;
    }
}

/// The docs of a client type, with those of the trait after a line that says which implementation it
/// calls, `whose`, and the attributes a client has as the trait does.
fn client_attrs(whose: &str, item: &ItemTrait, cx: &SpecContext) -> TokenStream {
    let docs = &cx.docs;
    let deprecated = attrs_named(&item.attrs, "deprecated");
    let separator = (!docs.is_empty()).then(|| quote!(#[doc = ""]));
    let summary = format!(
        " The client of the spec `{}` {whose}, which calls its operations over a transport.",
        cx.trait_ident.unraw()
    );

    quote! {
        #[doc = #summary]
        #separator
        #(#docs)*
        #(#deprecated)*
        #[allow(dead_code)]
    }
}

/// The impls that say which transports can carry `op`: those its client method accepts. The first
/// is of the hidden trait that seals `CallableWith`. There are none without a client method.
fn callable_impls(op: &ClaimedOp, marker: &Ident, cx: &SpecContext) -> Option<TokenStream> {
    let client = op.op.client.as_ref()?;
    let marker = cx.marker_named(marker);
    let transport = transport_param();
    let traits = ["spec::__private::Sealed", "spec::CallableWith"].map(|name| cx.paths.core(name));
    let bounds = client_method_bounds(client, &cx.paths);
    let cfgs = &op.cfgs;
    let generics = with_transport(&with_static(cx.generics(), &marker));
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let predicates = where_clause.map(|clause| &clause.predicates);
    let impls = traits.iter().map(|callable| {
        quote! {
            #(#cfgs)*
            impl #impl_generics #callable<#transport> for #marker
            where
                #bounds,
                #predicates
            {
            }
        }
    });

    Some(quote!(#(#impls)*))
}
