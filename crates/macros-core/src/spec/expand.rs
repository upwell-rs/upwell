//! The expansion of a spec trait.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{ItemTrait, TraitItem, TraitItemFn, parse_quote};

use crate::attr::attrs_named;
use crate::extend::ParseKeyed;
use crate::paths::Paths;

use super::descriptor::SpecIdentity;
use super::operation::ClaimedOp;
use super::{ParseSpecMethod, SpecArgs, SpecContext, SpecProtocol};
use super::{bridge, lower, names, ops, supertraits};

#[cfg(test)]
mod tests;

/// Lowers the spec trait `item` for the protocol `Ext`.
///
/// Every method the protocol claims becomes a method that returns a `Send` future, and the trait
/// gains the hidden items an implementation is registered through: its descriptor, its
/// registration constant and one call bridge per operation. Methods the protocol does not claim
/// are left as they are.
///
/// Beside the trait come the module named by `ops = ..`, or by the trait's name in snake case,
/// with a marker type per operation that implements `Operation` and the spec's descriptor
/// `SPEC`, and a hidden constant with the trait's name through which `extends(..)` of another
/// spec reaches that descriptor.
///
/// The request, response and error types of an operation become the associated types of its
/// marker's `Operation` impl, so they must be at least as visible as the trait, borrow nothing
/// and not use `Self`.
///
/// # Errors
///
/// When the protocol rejects the trait or a method, when a claimed method is not a valid
/// operation, when the trait is generic, when `extends(..)` names a path that is not a
/// supertrait, when the protocol's registration constant would take the descriptor's name, when
/// an operation or the trait gives no name for a marker or for the module or a name that is
/// taken, when two operations give the same marker name, or when a type the protocol hands in
/// borrows. Tokens of the protocol that do not parse are an error as well.
pub fn expand<Ext>(
    mut args: SpecArgs<Ext>,
    mut item: ItemTrait,
    paths: &Paths,
) -> syn::Result<TokenStream>
where
    Ext: ParseKeyed + ParseSpecMethod,
{
    let protocol = args.ext.spec_context(&item, paths)?;
    let identity = SpecIdentity::from_args(&mut args, &item);
    let cx = context(args.default_codec.take(), &item, paths, protocol);
    let module = names::module_ident(args.ops.take(), &item.ident)?;
    let descriptor = parse_quote!(&#module::SPEC);

    bridge::reject_reserved_registration(&cx.protocol)?;
    reject_generics(&item)?;
    supertraits::check_extends(&identity.extends, &item)?;

    let claimed = claim_methods(&mut args.ext, &mut item, &cx)?;
    let beside = ops::items(&item, &module, &identity, &claimed, &cx)?;

    supertraits::add_required(&mut item);
    bridge::add_items(&mut item, descriptor, claimed, &cx)?;

    Ok(quote!(#item #beside))
}

/// What the protocol is told about the trait while it parses the methods.
fn context(
    default_codec: Option<syn::Path>,
    item: &ItemTrait,
    paths: &Paths,
    protocol: SpecProtocol,
) -> SpecContext {
    let docs = attrs_named(&item.attrs, "doc");
    let cx = SpecContext::new(item.ident.clone(), paths.clone(), protocol).with_docs(docs);

    match default_codec {
        Some(codec) => cx.with_default_codec(codec),
        None => cx,
    }
}

/// Rejects a generic spec trait: its operations are described by types outside the trait, which
/// cannot name the trait's parameters.
fn reject_generics(item: &ItemTrait) -> syn::Result<()> {
    if item.generics.params.is_empty() {
        return Ok(());
    }

    Err(syn::Error::new_spanned(
        &item.generics,
        "a spec trait cannot be generic",
    ))
}

/// Offers every method to the protocol once, and checks and lowers those it claims. The errors of
/// all methods are reported together.
fn claim_methods<Ext: ParseSpecMethod>(
    ext: &mut Ext,
    item: &mut ItemTrait,
    cx: &SpecContext,
) -> syn::Result<Vec<ClaimedOp>> {
    let mut ops = Vec::new();
    let mut errors: Option<syn::Error> = None;

    for trait_item in &mut item.items {
        let TraitItem::Fn(method) = trait_item else {
            continue;
        };

        match claim_method(ext, method, cx) {
            Ok(op) => ops.extend(op),

            Err(error) => match &mut errors {
                Some(errors) => errors.combine(error),

                None => errors = Some(error),
            },
        }
    }

    errors.map_or(Ok(ops), Err)
}

/// Offers `method` to the protocol, and checks and lowers it when the protocol claims it.
fn claim_method<Ext: ParseSpecMethod>(
    ext: &mut Ext,
    method: &mut TraitItemFn,
    cx: &SpecContext,
) -> syn::Result<Option<ClaimedOp>> {
    let Some(op) = ext.parse_spec_method(method, cx)? else {
        return Ok(None);
    };
    let lowered = lower::lower_method(method)?;

    Ok(Some(ClaimedOp::new(method, lowered, op)))
}
