//! The expansion of a spec trait.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, ItemTrait, TraitItem, TraitItemFn, parse_quote};

use crate::attr::attrs_named;
use crate::extend::ParseKeyed;
use crate::paths::Paths;

use super::descriptor::SpecIdentity;
use super::operation::ClaimedOp;
use super::ops::ModuleNames;
use super::{ParseSpecMethod, SpecArgs, SpecContext, SpecOp, SpecShape};
use super::{bridge, client, features, lower, names, ops, supertraits};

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
/// The client `<Trait>Client<C>` comes beside the trait too, with a method per operation that
/// the protocol gave a client method and a `CallableWith` impl for its marker. `C` is the
/// transport. A second parameter, which defaults to `C`, is what the client holds it through. The
/// client implements `SpecClient`, whose `over` builds one over a shared or borrowed transport,
/// and is `Clone` when what it holds is. A `#[deprecated]` attribute of an operation is repeated on
/// its client method, and one of the trait on the client type.
///
/// For every spec `path::HealthApi` of `extends(..)`, the client has a method named by the last
/// segment of the path in snake case, `health_api()`, that gives `path::HealthApiClient` over the
/// same transport, borrowed. The client type is found by its name beside the written path, so a
/// spec that is imported under another name needs its client imported under the matching one:
/// `use path::{HealthApi as Probe, HealthApiClient as ProbeClient};` for `extends(Probe)`. The
/// client type exists only with the `client` feature, so a crate that is also built without it
/// imports the client on its own, under the same gate:
///
/// ```ignore
/// use path::HealthApi as Probe;
/// #[cfg(feature = "client")]
/// use path::HealthApiClient as ProbeClient;
/// ```
///
/// A client that an accessor gave hands on its borrow of the transport, so the client its own
/// accessor returns does not borrow it. Only a client that holds its transport as `C` or as `&C`
/// has accessors.
///
/// The client items are compiled only with the `client` feature of the crate that writes the
/// spec, and the registration constant and the call bridges only with its `server` feature. The
/// features of the macro crate have no part in it. A spec that extends one of another crate needs
/// that crate's halves too, so its own crate forwards both features in `Cargo.toml`:
///
/// ```toml
/// [features]
/// server = ["health/server"]
/// client = ["health/client"]
/// ```
///
/// A crate that does not declare both features gets an error that names the missing one. That
/// check is Cargo's `unexpected_cfgs` lint, not a rule of the language. It is silent, and the half
/// is missing without a word, when the compiler is not told the declared features (a build
/// without Cargo that passes no `--check-cfg`), when the crate is built as a dependency from a
/// registry or a git repository (Cargo caps the lints of those), and when the crate's own
/// `check-cfg` configuration expects the feature.
///
/// The module of the markers shares its namespace with crates: beside a trait `LedgerApi`, the
/// module `ledger_api` hides a crate `ledger_api`. Reach the crate as `::ledger_api`, or give the
/// module another name with `ops = ..`.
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
/// taken, when two operations give the same marker name, when an operation takes the name of the
/// client's constructor or of an extended spec's accessor, when an operation's client method calls
/// another shape than the operation has, when an extended spec gives no name
/// for its accessor or a name that is taken, or when a type the protocol hands in borrows. Tokens
/// of the protocol that do not parse are an error as well.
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
    let module = names::module_ident(args.ops.take(), &item.ident)?;
    let cx = SpecContext::new(item.ident.clone(), paths.clone(), protocol, module)
        .with_docs(attrs_named(&item.attrs, "doc"));
    let module = &cx.module;
    let descriptor = parse_quote!(&#module::SPEC);

    bridge::reject_reserved_registration(&cx.protocol)?;
    reject_generics(&item)?;
    supertraits::check_extends(&identity.extends, &item)?;

    let claimed = claim_methods(&mut args.ext, &mut item, &cx)?;
    let names = ModuleNames::new(&item, &claimed, &cx)?;
    let feature_check = features::declaration_check(&item.ident, &names.spec_cfgs);
    let module_items = ops::items(&item, &names, &identity, &claimed, &cx)?;
    let client_items = client::items(&item, &names, &identity.extends, &claimed, &args.ext, &cx)?;

    supertraits::add_required(&mut item);
    bridge::add_items(&mut item, descriptor, claimed, &cx)?;

    Ok(quote!(#item #feature_check #module_items #client_items))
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

    check_client_shape(&method.sig.ident, &op)?;

    let lowered = lower::lower_method(method)?;

    Ok(Some(ClaimedOp::new(method, lowered, op)))
}

/// Checks that the client method of the operation `ident` calls the shape the operation has. A
/// [`SpecShape::Message`] is the protocol's own, so any capability may carry it.
fn check_client_shape(ident: &Ident, op: &SpecOp) -> syn::Result<()> {
    let called = op.client.as_ref().map(|client| client.capability.into());

    match called {
        Some(called) if op.shape != SpecShape::Message && op.shape != called => {
            Err(syn::Error::new(
                ident.span(),
                format!(
                    "the operation `{ident}` has the shape `{:?}`, but its client method calls \
                     `{called:?}`",
                    op.shape
                ),
            ))
        }

        _ => Ok(()),
    }
}
