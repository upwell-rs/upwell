//! The expansion of a trait impl.

use proc_macro2::TokenStream;
use quote::{ToTokens as _, quote};
use syn::{Attribute, ItemImpl, Path};

use crate::errors::combine_errors;
use crate::gate::{gate_items, native_only};
use crate::methods::MethodArgs;
use crate::paths::Paths;

use super::classify::{Classified, classify};
use super::split::{self, SplitTarget};
use super::{ParseSpecImpl, alias, markers, register};

#[cfg(test)]
pub(super) mod tests;

/// Expands the impl `item` of the trait `spec` for the protocol `Ext`: the block itself, with every
/// method that has context parameters split, the registration of the implementation, and its client
/// if `client = ..` names one. A block without such a method is emitted unchanged.
///
/// A rejected block is kept beside its diagnostics, without the methods that cannot be in it and
/// with the spec's signatures, so that code which uses the implementation reports nothing on top. Its client is
/// kept for the same reason.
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
    let Classified {
        methods,
        mut errors,
    } = match &protocol {
        Ok(_) => classify(&mut args.ext, &item, paths),
        Err(_) => Classified::default(),
    };
    let address = protocol
        .as_ref()
        .ok()
        .and_then(|protocol| protocol.address.as_ref());
    let client = alias::client_alias(args.client.as_ref(), spec, &item, address, paths)
        .unwrap_or_else(|error| {
            errors.push(error);

            None
        });
    let checked = protocol.and_then(|protocol| {
        let address = client
            .as_ref()
            .map_or(protocol.address.as_ref(), |client| Some(&client.address));
        let registration = register::items(
            spec,
            &item,
            &methods,
            &protocol.name,
            address,
            protocol.register,
            paths,
        );

        combine_checks(&args, &item, errors, registration)
            .map(|registration| (protocol.call_context, registration))
    });
    let (server_gate, client) = client
        .map(|client| (client.server_gate, client.items))
        .unzip();

    match (checked, misplaced) {
        (Ok((call_context, registration)), None) => {
            let target = SplitTarget {
                spec,
                call_context: &call_context,
                paths,
            };
            let block = split::split(item, methods, &target);

            let server = native_only(on_server(
                quote!(#block #registration),
                server_gate.as_ref(),
            ));

            quote!(#server #client)
        }
        (checked, misplaced) => {
            let errors = combine_errors(checked.err().into_iter().chain(misplaced))
                .map(syn::Error::into_compile_error);

            split::restore_signatures(&mut item, methods);

            let block = on_server(item.into_token_stream(), server_gate.as_ref());

            quote!(#errors #block #client)
        }
    }
}

/// `tokens`, a sequence of items, with the attribute `gate` on each if there is one.
fn on_server(tokens: TokenStream, gate: Option<&Attribute>) -> TokenStream {
    match gate {
        Some(gate) => gate_items(tokens, gate),
        None => tokens,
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
