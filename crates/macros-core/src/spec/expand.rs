//! The expansion of a spec trait.

use heck::ToSnakeCase as _;
use proc_macro2::TokenStream;
use quote::quote;
use syn::ext::IdentExt as _;
use syn::{ItemTrait, LitStr, TraitItem, TraitItemFn};

use crate::attr::attrs_named;
use crate::extend::ParseKeyed;
use crate::paths::Paths;

use super::operation::ClaimedOp;
use super::{ParseSpecMethod, SpecArgs, SpecContext, SpecProtocol};
use super::{bridge, lower, supertraits};

#[cfg(test)]
mod tests;

/// Lowers the spec trait `item` for the protocol `Ext`.
///
/// Every method the protocol claims becomes a method that returns a `Send` future, and the trait
/// gains the hidden items an implementation is registered through: its descriptor, its
/// registration constant and one call bridge per operation. Methods the protocol does not claim
/// are left as they are.
///
/// # Errors
///
/// When the protocol rejects the trait or a method, when a claimed method is not a valid
/// operation, when the trait is generic, when `extends(..)` names a path that is not a
/// supertrait, or when the protocol's registration constant would take the descriptor's name.
/// Tokens of the protocol that do not parse are an error as well.
pub fn expand<Ext>(
    mut args: SpecArgs<Ext>,
    mut item: ItemTrait,
    paths: &Paths,
) -> syn::Result<TokenStream>
where
    Ext: ParseKeyed + ParseSpecMethod,
{
    let protocol = args.ext.spec_context(&item, paths)?;
    let id = spec_id(args.id.take(), &item);
    let cx = context(args.default_codec.take(), &item, paths, protocol);
    let descriptor = supertraits::descriptor(&id, &args.extends, paths);

    bridge::reject_reserved_registration(&cx.protocol)?;
    reject_generics(&item)?;
    supertraits::check_extends(&args.extends, &item)?;

    let ops = claim_methods(&mut args.ext, &mut item, &cx)?;

    supertraits::add_required(&mut item);
    bridge::add_items(&mut item, descriptor, ops, &cx)?;

    Ok(quote!(#item))
}

/// The spec's identifier: the `id` argument, or the trait's name in snake case.
fn spec_id(id: Option<LitStr>, item: &ItemTrait) -> LitStr {
    id.unwrap_or_else(|| {
        let name = item.ident.unraw().to_string();

        LitStr::new(&name.to_snake_case(), item.ident.span())
    })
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
