//! The expansion of a trait impl.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{ItemImpl, Path};

use crate::errors::combine_errors;
use crate::gate::native_only;
use crate::methods::MethodArgs;
use crate::paths::Paths;

use super::classify::{Classified, classify};
use super::split::{self, SplitTarget};
use super::{ParseSpecImpl, markers, register};

#[cfg(test)]
pub(super) mod tests;

/// Expands the impl `item` of the trait `spec` for the protocol `Ext`: the block itself, with every
/// method that has context parameters split, and the registration of the implementation. A block
/// without such a method is emitted unchanged.
///
/// A rejected block is kept beside its diagnostics, without the methods that cannot be in it and
/// with the spec's signatures, so that code which uses the implementation reports nothing on top.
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
    let protocol = args.ext.spec_impl(&item, paths);
    let Classified { methods, errors } = match &protocol {
        Ok(_) => classify(&mut args.ext, &item, paths),
        Err(_) => Classified::default(),
    };
    let checked = protocol.and_then(|protocol| {
        let registration = register::items(
            spec,
            &item,
            &methods,
            &protocol.name,
            protocol.address.as_ref(),
            protocol.register,
            paths,
        );

        combine_checks(&args, &item, errors, registration)
            .map(|registration| (protocol.call_context, registration))
    });

    match (checked, misplaced) {
        (Ok((call_context, registration)), None) => {
            let target = SplitTarget {
                spec,
                call_context: &call_context,
                paths,
            };
            let block = split::split(item, methods, &target);

            native_only(quote!(#block #registration))
        }
        (checked, misplaced) => {
            let errors = combine_errors(checked.err().into_iter().chain(misplaced))
                .map(syn::Error::into_compile_error);

            split::restore_signatures(&mut item, methods);

            quote!(#errors #item)
        }
    }
}

/// Checks the block and the macro's arguments, and returns `registration` if nothing is wrong, or
/// everything that is: with the block, with its context parameters (`errors`) and with the
/// registration.
fn combine_checks<Ext>(
    args: &MethodArgs<Ext>,
    item: &ItemImpl,
    errors: Vec<syn::Error>,
    registration: syn::Result<TokenStream>,
) -> syn::Result<TokenStream> {
    let (registration, unregistered) = match registration {
        Ok(registration) => (registration, None),
        Err(error) => (TokenStream::new(), Some(error)),
    };
    let errors = [reject_generics(item), reject_factory_slice(args)]
        .into_iter()
        .filter_map(Result::err)
        .chain(errors)
        .chain(unregistered);

    combine_errors(errors).map_or(Ok(registration), Err)
}

/// Rejects a generic block: a registration names one type, so it cannot stand for every
/// instance.
fn reject_generics(item: &ItemImpl) -> syn::Result<()> {
    if item.generics.params.is_empty() {
        return Ok(());
    }

    Err(syn::Error::new_spanned(
        &item.generics,
        "a spec impl cannot be generic, since it is registered for one type; write one impl for \
         each type",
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
