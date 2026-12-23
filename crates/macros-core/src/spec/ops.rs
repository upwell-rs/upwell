//! The module of a spec: one marker type per operation and the spec's descriptor.
//!
//! Only the markers and the descriptor constant are inside the module. Everything that is
//! written with the types and paths of the trait, the `Operation` impls, the protocol's marker
//! impls and the descriptor's value, is emitted beside the trait, so it resolves as the trait
//! writes it and no marker shadows a type.

use std::collections::HashMap;

use heck::{ToSnakeCase as _, ToUpperCamelCase as _};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::ext::IdentExt as _;
use syn::{Attribute, Ident, ItemConst, ItemImpl, ItemTrait, Visibility, parse_quote};

use crate::attr::attrs_named;

use super::SpecContext;
use super::descriptor::{SpecIdentity, descriptor, shape_path};
use super::operation::ClaimedOp;

#[cfg(test)]
mod tests;

/// The name of the descriptor constant of a spec's module.
const DESCRIPTOR_CONST: &str = "SPEC";

/// The type in a spec's module through which the descriptor's value is written beside the trait.
const DESCRIPTOR_HOLDER: &str = "__UpwellSpec";

/// The name of the marker type of the operation `op`: its name in PascalCase, with the span of
/// `op`. A protocol names the marker so in the tokens it hands to
/// [`SpecOp::with_op_impls`](super::SpecOp::with_op_impls).
///
/// # Errors
///
/// When the PascalCase form of the name is no identifier, as for `__` or `self_`.
pub fn marker_ident(op: &Ident) -> syn::Result<Ident> {
    let name = op.unraw().to_string().to_upper_camel_case();

    syn::parse_str::<Ident>(&name)
        .map(|marker| Ident::new(&marker.to_string(), op.span()))
        .map_err(|_| {
            syn::Error::new(
                op.span(),
                format!("`{op}` cannot name an operation: `{name}` is not a marker type name"),
            )
        })
}

/// The name of the module of the spec trait `trait_ident`: the `ops` argument, or the trait's
/// name in snake case, raw if that is a keyword.
///
/// # Errors
///
/// When the trait's name in snake case is a keyword that cannot be a raw identifier.
pub(super) fn module_ident(ops: Option<Ident>, trait_ident: &Ident) -> syn::Result<Ident> {
    let name = trait_ident.unraw().to_string().to_snake_case();
    let span = trait_ident.span();

    if let Some(ops) = ops {
        return Ok(ops);
    }

    if matches!(name.as_str(), "crate" | "self" | "super" | "_") {
        return Err(syn::Error::new(
            span,
            format!("`{name}` cannot name a module; name it with `ops = ..`"),
        ));
    }

    if name != "gen" && syn::parse_str::<Ident>(&name).is_ok() {
        return Ok(Ident::new(&name, span));
    }

    Ok(Ident::new_raw(&name, span))
}

/// The items emitted beside the spec trait `item`: the module `module` with its markers and its
/// descriptor `SPEC`, the impls of the markers and the hidden constant with the trait's name,
/// through which an extending spec reaches the descriptor.
///
/// # Errors
///
/// When an operation's name gives no marker name, when two operations give the same marker name
/// or when the protocol's marker impls do not parse.
pub(super) fn items(
    item: &ItemTrait,
    module: &Ident,
    identity: &SpecIdentity,
    ops: &[ClaimedOp],
    cx: &SpecContext,
) -> syn::Result<TokenStream> {
    let markers = markers(ops)?;
    let spec_cfgs = attrs_named(&item.attrs, "cfg");
    let module_items = module_items(item, module, ops, &markers, cx);
    let descriptor = descriptor(identity, ops, cx);
    let descriptor_ty = cx.paths.core("spec::SpecDescriptor");
    let holder = format_ident!("{DESCRIPTOR_HOLDER}");
    let spec_const = format_ident!("{DESCRIPTOR_CONST}");
    let vis = &item.vis;
    let trait_ident = &item.ident;
    let impls = ops
        .iter()
        .zip(&markers)
        .map(|(op, marker)| marker_impls(op, marker, module, &spec_cfgs, cx))
        .collect::<syn::Result<Vec<_>>>()?;

    Ok(quote! {
        #module_items

        #(#spec_cfgs)*
        #[allow(dead_code)]
        impl #module::#holder {
            const VALUE: #descriptor_ty = #descriptor;
        }

        #(#impls)*

        #(#spec_cfgs)*
        #[doc(hidden)]
        #[allow(non_upper_case_globals, dead_code)]
        #vis const #trait_ident: &'static #descriptor_ty = &#module::#spec_const;
    })
}

/// The marker name of every operation, in order.
///
/// Two operations may share a marker name when both are conditional, since at most one of them
/// may be compiled; the compiler reports them if both are.
fn markers(ops: &[ClaimedOp]) -> syn::Result<Vec<Ident>> {
    let mut seen: HashMap<String, &ClaimedOp> = HashMap::new();
    let mut markers = Vec::with_capacity(ops.len());

    for op in ops {
        let marker = marker_ident(&op.sig.ident)?;

        if let Some(first) = seen.insert(marker.to_string(), op)
            && (first.cfgs.is_empty() || op.cfgs.is_empty())
        {
            return Err(syn::Error::new(
                op.sig.ident.span(),
                format!(
                    "the operations `{}` and `{}` would both have the marker `{marker}`",
                    first.sig.ident, op.sig.ident
                ),
            ));
        }

        markers.push(marker);
    }

    Ok(markers)
}

/// The module of the spec: the marker types, the holder of the descriptor's value and `SPEC`.
fn module_items(
    item: &ItemTrait,
    module: &Ident,
    ops: &[ClaimedOp],
    markers: &[Ident],
    cx: &SpecContext,
) -> TokenStream {
    let spec_cfgs = attrs_named(&item.attrs, "cfg");
    let vis = &item.vis;
    let inner = inner_visibility(vis);
    let descriptor_ty = cx.paths.core("spec::SpecDescriptor");
    let holder = format_ident!("{DESCRIPTOR_HOLDER}");
    let spec_const = format_ident!("{DESCRIPTOR_CONST}");
    let module_doc = format!(" The operations of the spec `{}`.", item.ident.unraw());
    let markers = ops.iter().zip(markers).map(|(op, marker)| {
        let cfgs = &op.cfgs;
        let docs: &[Attribute] = &op.docs;

        quote! {
            #(#cfgs)*
            #(#docs)*
            #[allow(dead_code)]
            #inner struct #marker;
        }
    });

    quote! {
        #(#spec_cfgs)*
        #[doc = #module_doc]
        #vis mod #module {
            #(#markers)*

            #[doc(hidden)]
            #inner struct #holder;

            #[doc = " The descriptor of the spec."]
            #[allow(dead_code)]
            #inner const #spec_const: #descriptor_ty = #holder::VALUE;
        }
    }
}

/// The `Operation` impl of the operation's marker, and the protocol's impls in a block where the
/// marker is in scope. Both repeat the `#[cfg]` attributes of the trait and of the operation.
fn marker_impls(
    op: &ClaimedOp,
    marker: &Ident,
    module: &Ident,
    spec_cfgs: &[Attribute],
    cx: &SpecContext,
) -> syn::Result<TokenStream> {
    let operation = cx.paths.core("spec::Operation");
    let shape_ty = cx.paths.core("spec::Shape");
    let shape = shape_path(op.op.shape, &cx.paths);
    let name = op.name();
    let cfgs: Vec<&Attribute> = spec_cfgs.iter().chain(&op.cfgs).collect();
    let input = &op.op.input;
    let output = &op.op.output;
    let error = &op.op.error;
    let op_impls = &op.op.op_impls;
    let operation_impl: ItemImpl = syn::parse2(quote! {
        impl #operation for #module::#marker {
            const NAME: &'static str = #name;
            const SHAPE: #shape_ty = #shape;
            type Input = #input;
            type Output = #output;
            type Error = #error;
        }
    })?;

    let scope = (!op_impls.is_empty())
        .then(|| {
            syn::parse2::<ItemConst>(quote! {
                const _: () = {
                    #[allow(unused_imports)]
                    use #module::#marker;

                    #op_impls
                };
            })
        })
        .transpose()?
        .map(|scope| quote!(#(#cfgs)* #scope));

    Ok(quote!(#(#cfgs)* #operation_impl #scope))
}

/// The visibility inside a module of an item that is to be as visible as one with `vis` beside
/// that module.
fn inner_visibility(vis: &Visibility) -> Visibility {
    let restricted = match vis {
        Visibility::Public(_) => return vis.clone(),
        Visibility::Inherited => return parse_quote!(pub(super)),
        Visibility::Restricted(restricted) => restricted,
    };
    let path = &restricted.path;

    match path.segments.first() {
        Some(first) if first.ident == "self" => parse_quote!(pub(super)),
        Some(first) if first.ident == "super" => parse_quote!(pub(in super::#path)),
        _ => vis.clone(),
    }
}
