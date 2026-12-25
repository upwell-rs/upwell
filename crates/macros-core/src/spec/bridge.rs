//! The hidden items of a lowered spec trait, through which an implementation is registered and
//! called. They have defaults, so an implementer never writes them, and they are reached as
//! `<T as Spec>::..`, so they follow the trait through renames and re-exports.

use proc_macro2::Span;
use quote::{format_ident, quote};
use syn::ext::IdentExt as _;
use syn::{
    Block, Expr, FnArg, Ident, ItemTrait, Signature, Token, TraitItem, TraitItemConst, TraitItemFn,
    Type, parse_quote,
};

use super::body::async_fn_body;
use super::features::SpecFeature;
use super::operation::ClaimedOp;
use super::{SpecContext, SpecProtocol};

#[cfg(test)]
mod tests;

/// The hidden constant that holds the spec's descriptor.
pub(crate) const SPEC_CONST: &str = "__UPWELL_SPEC";

/// The hidden constant that says whether the spec crate has its `server` feature on.
pub(crate) const SERVER_CONST: &str = "__UPWELL_SERVER";

/// The name of a call bridge's context parameter, which no parameter of an operation can have.
pub(super) const CALL_CONTEXT: &str = "cx";

/// The name of the call context in a bridge, with the call-site span. A protocol names it so in
/// the dispatch it hands to [`SpecOp::with_dispatch`](super::SpecOp::with_dispatch) and in the
/// [`from_call`](crate::methods::ContextResolution::from_call) of a context parameter.
#[must_use]
pub fn call_context_ident() -> Ident {
    Ident::new(CALL_CONTEXT, Span::call_site())
}

/// The name of the hidden call bridge of the operation `op`, `__upwell_call_<op>`, with the span
/// of `op`. A protocol calls the bridge by this name in the route it hands to
/// [`SpecOp::with_route`](super::SpecOp::with_route).
pub fn bridge_ident(op: &Ident) -> Ident {
    format_ident!("__upwell_call_{}", op.unraw(), span = op.span())
}

/// The signature of the call bridge of the operation with the signature `sig`: the bridge's name,
/// and the call context after the receiver.
///
/// Its `self` is generated like the body of the bridge: the user's `self` has the hygiene of the
/// user's tokens, which differs when the method comes from a declarative macro.
pub(crate) fn bridge_signature(mut sig: Signature, call_context: &Type) -> Signature {
    let context = call_context_ident();

    sig.ident = bridge_ident(&sig.ident);

    if let Some(FnArg::Receiver(receiver)) = sig.inputs.first_mut() {
        receiver.self_token = Token![self](Span::call_site());
    }

    sig.inputs
        .insert(1, parse_quote!(#context: &mut #call_context));

    sig
}

/// The name of the hidden registration constant, `__UPWELL_<REGISTRATION>`, with the span of
/// `registration`, which is the
/// [`SpecProtocol::registration_ident`](super::SpecProtocol::registration_ident) of the protocol.
/// A protocol reads the constant by this name where it registers an implementation.
pub fn registration_const_ident(registration: &Ident) -> Ident {
    format_ident!("__UPWELL_{}", registration)
}

/// Rejects a protocol whose registration constant would have the name of another hidden constant.
pub(super) fn reject_reserved_registration(protocol: &SpecProtocol) -> syn::Result<()> {
    let ident = &protocol.registration_ident;
    let constant = registration_const_ident(ident);
    let holds = if constant == SPEC_CONST {
        "the spec's descriptor"
    } else if constant == SERVER_CONST {
        "the spec's `server` feature"
    } else {
        return Ok(());
    };

    Err(syn::Error::new(
        ident.span(),
        format!("`{ident}` is reserved for {holds}"),
    ))
}

/// Adds the hidden items of the spec to its trait: the constants after the trait's own types and
/// constants, and the call bridges after its methods. The registration constant and the bridges
/// are compiled only with the `server` feature of the spec crate. The descriptor and the constant
/// that says whether that feature is on are always there, for the checks of an implementation.
///
/// # Errors
///
/// When the protocol's dispatch or route tokens do not parse.
pub(super) fn add_items(
    item: &mut ItemTrait,
    descriptor: Expr,
    ops: Vec<ClaimedOp>,
    cx: &SpecContext,
) -> syn::Result<()> {
    let constants = [
        TraitItem::Const(descriptor_const(descriptor, cx)),
        TraitItem::Const(server_const(cx)),
        TraitItem::Const(registration_const(&ops, cx)?),
    ];
    let bridges = ops
        .into_iter()
        .map(|op| call_bridge(op, cx).map(TraitItem::Fn))
        .collect::<syn::Result<Vec<_>>>()?;
    let after_constants = item
        .items
        .iter()
        .rposition(|item| matches!(item, TraitItem::Type(_) | TraitItem::Const(_)))
        .map_or(0, |last| last + 1);

    item.items.extend(bridges);
    item.items
        .splice(after_constants..after_constants, constants);

    Ok(())
}

/// `__UPWELL_SPEC`, the spec's descriptor.
fn descriptor_const(descriptor: Expr, cx: &SpecContext) -> TraitItemConst {
    let name = format_ident!("{SPEC_CONST}");
    let ty = cx.paths.core("spec::SpecDescriptor");

    parse_quote! {
        #[doc(hidden)]
        const #name: &'static #ty = #descriptor;
    }
}

/// `__UPWELL_SERVER`, whether the spec crate has its `server` feature on.
fn server_const(cx: &SpecContext) -> TraitItemConst {
    let name = format_ident!("{SERVER_CONST}");
    let enabled = SpecFeature::Server.enabled(cx.trait_ident.span());

    parse_quote! {
        #[doc(hidden)]
        const #name: bool = #enabled;
    }
}

/// `__UPWELL_<REGISTRATION>`, a slice with the route of every operation that has one. A route may
/// name a deprecated operation.
fn registration_const(ops: &[ClaimedOp], cx: &SpecContext) -> syn::Result<TraitItemConst> {
    let name = registration_const_ident(&cx.protocol.registration_ident);
    let ty = &cx.protocol.registration_ty;
    let gate = SpecFeature::Server.gate(cx.trait_ident.span());
    let routes = ops.iter().filter(|op| !op.op.route.is_empty()).map(|op| {
        let cfgs = &op.cfgs;
        let route = &op.op.route;

        quote!(#(#cfgs)* #route)
    });

    syn::parse2(quote! {
        #gate
        #[doc(hidden)]
        #[allow(deprecated)]
        const #name: #ty = &[#(#routes),*];
    })
}

/// `__upwell_call_<op>`, the operation called with the protocol's call context.
///
/// The bridge allows the lints on what it takes from the user and the protocol: a deprecated
/// operation, the names and types of the parameters, which its signature repeats, and a dispatch
/// that does not use them all. The user's own lint levels on the parameters are left out, so that
/// none of them applies here.
fn call_bridge(mut op: ClaimedOp, cx: &SpecContext) -> syn::Result<TraitItemFn> {
    let gate = SpecFeature::Server.gate(cx.trait_ident.span());

    clear_parameter_attrs(&mut op.sig);

    let body = bridge_body(&op, cx)?;
    let ClaimedOp { sig, cfgs, .. } = op;
    let sig = bridge_signature(sig, &cx.protocol.call_context);

    Ok(parse_quote! {
        #(#cfgs)*
        #gate
        #[doc(hidden)]
        #[allow(
            deprecated,
            non_snake_case,
            unused_variables,
            clippy::all,
            clippy::pedantic
        )]
        #sig #body
    })
}

/// Removes the attributes of every parameter of `sig`, the receiver included.
fn clear_parameter_attrs(sig: &mut Signature) {
    for arg in &mut sig.inputs {
        match arg {
            FnArg::Receiver(receiver) => receiver.attrs.clear(),
            FnArg::Typed(arg) => arg.attrs.clear(),
        }
    }
}

/// The protocol's dispatch tokens as the body of an async function, or a plain call of the
/// operation without them. The call names the trait, since a supertrait may have a method of the
/// same name.
fn bridge_body(op: &ClaimedOp, cx: &SpecContext) -> syn::Result<Block> {
    let dispatch = &op.op.dispatch;
    let context = call_context_ident();
    let trait_ident = &cx.trait_ident;
    let ident = &op.sig.ident;
    let params = &op.lowered.params;

    if !dispatch.is_empty() {
        let body = syn::parse2(quote!({ #dispatch }))?;

        return Ok(async_fn_body(
            &op.sig,
            &op.lowered.output,
            &body,
            Span::call_site(),
        ));
    }

    Ok(parse_quote!({
        let _ = #context;

        <Self as #trait_ident>::#ident(self #(, #params)*)
    }))
}
