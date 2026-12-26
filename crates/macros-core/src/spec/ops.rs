//! The module of a spec: one marker type per operation and the spec's descriptor.
//!
//! Only the markers, the descriptor constant and the hidden type and trait it is read through
//! are inside the module, which names no path of the trait's module. Everything that is written
//! with the types and paths of the trait, the `Operation` impls, the protocol's marker impls and
//! the descriptor's type and value, is emitted beside the trait, so it resolves as the trait
//! writes it and no marker shadows a type.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::ext::IdentExt as _;
use syn::{Attribute, Generics, Ident, ItemConst, ItemImpl, ItemTrait, Path};

use crate::attr::attrs_named;

use super::SpecContext;
use super::descriptor::{SpecIdentity, descriptor, shape_path};
use super::generics::with_static;
use super::marker::definition;
use super::names::{DESCRIPTOR_CONST, DESCRIPTOR_HOLDER, DESCRIPTOR_TRAIT, markers};
use super::operation::ClaimedOp;
use super::scope::inner_visibility;
use super::types::associated_type;

#[cfg(test)]
mod tests;

/// The names that the module of a spec and the items beside it share.
pub(super) struct ModuleNames<'a> {
    /// The module's name.
    pub(super) module: &'a Ident,
    /// The marker name of every operation, in order.
    pub(super) markers: Vec<Ident>,
    /// The trait's `#[cfg]` attributes, which every item of the spec repeats.
    pub(super) spec_cfgs: Vec<Attribute>,
    /// The descriptor's type, as the trait's module names it.
    pub(super) descriptor_ty: Path,
    /// The type in the module that stands for the spec.
    pub(super) holder: Ident,
    /// The trait in the module through which it names the descriptor's type and value.
    describer: Ident,
    /// The descriptor constant of the module.
    pub(super) spec_const: Ident,
}

impl<'a> ModuleNames<'a> {
    /// The names for the spec trait `item` that `cx` describes, whose operations are `ops`.
    ///
    /// # Errors
    ///
    /// When an operation's name gives no marker name or a name the module reserves, or when two
    /// operations give the same marker name.
    pub(super) fn new(
        item: &ItemTrait,
        ops: &[ClaimedOp],
        cx: &'a SpecContext,
    ) -> syn::Result<Self> {
        Ok(Self {
            module: &cx.module,
            markers: markers(ops)?,
            spec_cfgs: attrs_named(&item.attrs, "cfg"),
            descriptor_ty: cx.paths.core("spec::SpecDescriptor"),
            holder: format_ident!("{DESCRIPTOR_HOLDER}"),
            describer: format_ident!("{DESCRIPTOR_TRAIT}"),
            spec_const: format_ident!("{DESCRIPTOR_CONST}"),
        })
    }
}

/// The items emitted beside the spec trait `item`: the module of `names` with its markers and its
/// descriptor `SPEC`, the impls of the markers and the hidden constant with the trait's name,
/// through which an extending spec reaches the descriptor.
///
/// # Errors
///
/// When an operation's type borrows or when the protocol's marker impls do not parse.
pub(super) fn items(
    item: &ItemTrait,
    names: &ModuleNames<'_>,
    identity: &SpecIdentity,
    ops: &[ClaimedOp],
    cx: &SpecContext,
) -> syn::Result<TokenStream> {
    let module_items = module_items(item, ops, names, cx.generics());
    let descriptor = descriptor(identity, ops, cx);
    let vis = &item.vis;
    let trait_ident = &item.ident;
    let impls = ops
        .iter()
        .zip(&names.markers)
        .map(|(op, marker)| marker_impls(op, marker, names, cx))
        .collect::<syn::Result<Vec<_>>>()?;
    let ModuleNames {
        module,
        spec_cfgs,
        descriptor_ty,
        holder,
        describer,
        spec_const,
        ..
    } = names;

    Ok(quote! {
        #module_items

        #(#spec_cfgs)*
        impl #module::#describer for #module::#holder {
            type Ty = #descriptor_ty;
            const VALUE: Self::Ty = #descriptor;
        }

        #(#impls)*

        #(#spec_cfgs)*
        #[doc(hidden)]
        #[allow(non_upper_case_globals, dead_code)]
        #vis const #trait_ident: &'static #descriptor_ty = &#module::#spec_const;
    })
}

/// The module of the spec: the marker types, `SPEC` and the hidden type and trait `SPEC` is read
/// through.
///
/// No path of the trait's module is named inside: the descriptor's type and value are associated
/// items of the hidden trait, which is implemented beside the spec trait.
///
/// The markers have the parameters of the trait, `generics`, without their bounds.
fn module_items(
    item: &ItemTrait,
    ops: &[ClaimedOp],
    names: &ModuleNames<'_>,
    generics: &Generics,
) -> TokenStream {
    let ModuleNames {
        module,
        markers,
        spec_cfgs,
        holder,
        describer,
        spec_const,
        ..
    } = names;
    let vis = &item.vis;
    let inner = inner_visibility(vis);
    let trait_name = item.ident.unraw();
    let module_doc = format!(" The operations of the spec `{trait_name}`.");
    let markers = ops
        .iter()
        .zip(markers)
        .map(|(op, marker)| definition(op, marker, &trait_name, generics, &inner));

    quote! {
        #(#spec_cfgs)*
        #[doc = #module_doc]
        #vis mod #module {
            #(#markers)*

            #[doc = " Stands for the spec: its descriptor is written on it, and it is the instance of the"]
            #[doc = " client that calls the spec's own address."]
            #[doc(hidden)]
            #inner struct #holder;

            #[doc = " Gives the module the descriptor, which is written beside the trait."]
            #[doc(hidden)]
            #inner trait #describer {
                type Ty;

                const VALUE: Self::Ty;
            }

            #[doc = " The descriptor of the spec, a `SpecDescriptor`."]
            #[allow(dead_code)]
            #inner const #spec_const: <#holder as #describer>::Ty = <#holder as #describer>::VALUE;
        }
    }
}

/// The `Operation` impl of the operation's marker, and the protocol's impls in a block of their
/// own. Both repeat the `#[cfg]` attributes of the trait and of the operation, and the first the
/// parameters of the trait.
fn marker_impls(
    op: &ClaimedOp,
    marker: &Ident,
    names: &ModuleNames<'_>,
    cx: &SpecContext,
) -> syn::Result<TokenStream> {
    let ModuleNames {
        module,
        descriptor_ty,
        spec_const,
        ..
    } = names;
    let operation = cx.paths.core("spec::Operation");
    let shape_ty = cx.paths.core("spec::Shape");
    let shape = shape_path(op.op.shape, &cx.paths);
    let name = op.name();
    let cfgs: Vec<&Attribute> = names.spec_cfgs.iter().chain(&op.cfgs).collect();
    let input = associated_type("Input", &op.op.types.input)?;
    let output = associated_type("Output", &op.op.types.output)?;
    let error = associated_type("Error", &op.op.types.error)?;
    let op_impls = &op.op.op_impls;
    let marker = cx.marker_named(marker);
    let generics = with_static(cx.generics(), &marker);
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let operation_impl: ItemImpl = syn::parse2(quote! {
        impl #impl_generics #operation for #marker #where_clause {
            const NAME: &'static str = #name;
            const SHAPE: #shape_ty = #shape;
            const SPEC: &'static #descriptor_ty = &#module::#spec_const;
            #input
            #output
            #error
        }
    })?;
    let scope = (!op_impls.is_empty())
        .then(|| {
            syn::parse2::<ItemConst>(quote! {
                const _: () = {
                    #op_impls
                };
            })
        })
        .transpose()?
        .map(|scope| quote!(#(#cfgs)* #scope));

    Ok(quote!(#(#cfgs)* #operation_impl #scope))
}
