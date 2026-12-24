//! The expansion of a trait impl.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{FnArg, ImplItem, ItemImpl, Path};

use crate::errors::combine_errors;
use crate::gate::native_only;
use crate::methods::MethodArgs;
use crate::paths::Paths;

use super::{ParseSpecImpl, markers, register};

#[cfg(test)]
mod tests;

/// Expands the impl `item` of the trait `spec` for the protocol `Ext`: the block itself, unchanged,
/// and the registration of the implementation.
///
/// A rejected block is kept beside its diagnostics, without the methods that cannot be in it, so
/// that code which uses the implementation reports nothing on top.
pub(in crate::methods) fn expand<Ext>(
    mut args: MethodArgs<Ext>,
    spec: &Path,
    mut item: ItemImpl,
    paths: &Paths,
) -> TokenStream
where
    Ext: ParseSpecImpl,
{
    let misplaced = markers::take_misplaced(&mut item);
    let registration = registration(&mut args, spec, &item, paths);

    match (registration, misplaced) {
        (Ok(registration), None) => native_only(quote!(#item #registration)),
        (registration, misplaced) => {
            let errors = combine_errors(registration.err().into_iter().chain(misplaced))
                .map(syn::Error::into_compile_error);

            quote!(#errors #item)
        }
    }
}

/// Asks the protocol about the block, checks the block and returns its registration.
fn registration<Ext>(
    args: &mut MethodArgs<Ext>,
    spec: &Path,
    item: &ItemImpl,
    paths: &Paths,
) -> syn::Result<TokenStream>
where
    Ext: ParseSpecImpl,
{
    let protocol = args.ext.spec_impl(item, paths)?;

    reject_generics(item)?;
    reject_factory_slice(args)?;
    reject_context_params(&mut args.ext, item, paths)?;

    register::items(spec, item, protocol, paths)
}

/// Rejects a generic block: a registration names one type, so it cannot stand for every
/// instance.
fn reject_generics(item: &ItemImpl) -> syn::Result<()> {
    if item.generics.params.is_empty() {
        return Ok(());
    }

    Err(syn::Error::new_spanned(
        &item.generics,
        "a spec impl cannot be generic, since it is registered for one type",
    ))
}

/// Rejects the `factory_slice` argument, which names where an inherent block registers its
/// factories and hooks.
fn reject_factory_slice<Ext>(args: &MethodArgs<Ext>) -> syn::Result<()> {
    match &args.factory_slice {
        Some(slice) => Err(syn::Error::new(
            slice.span(),
            "`factory_slice` has no use on a spec impl, which has no factories or hooks",
        )),
        None => Ok(()),
    }
}

/// Rejects a parameter that the protocol takes for a context parameter.
fn reject_context_params<Ext: ParseSpecImpl>(
    ext: &mut Ext,
    item: &ItemImpl,
    paths: &Paths,
) -> syn::Result<()> {
    let methods = item.items.iter().filter_map(|item| match item {
        ImplItem::Fn(method) => Some(method),
        _ => None,
    });

    for arg in methods.flat_map(|method| &method.sig.inputs) {
        let FnArg::Typed(arg) = arg else {
            continue;
        };

        if ext.context_param(arg, paths)?.is_some() {
            return Err(syn::Error::new_spanned(
                arg,
                "context parameters are not supported in a spec impl yet",
            ));
        }
    }

    Ok(())
}
