//! The client of an implementation, which `client = <vis> Name` generates beside its block.
//!
//! It is an alias of the spec's client `<Trait>ClientAt` for a hidden type, the `SpecInstance` of
//! the implementation. That type is not gated: it holds the address, which the registration of the
//! block reads too, so that the server and the clients of an implementation cannot disagree.
//!
//! The two halves are gated as those of a spec are, on features of the crate that writes the block:
//! the alias on `client`, and the block with its registration on `server`. The macro gates the block
//! itself, since the user cannot: the compiler evaluates a `#[cfg]` on the block before the macro
//! runs, wherever it is written, and one that is false takes the client with it. A block without
//! `client = ..` has no gate of these, and its crate needs neither feature.

use std::mem;

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens as _, format_ident, quote};
use syn::ext::IdentExt as _;
use syn::{Attribute, Expr, GenericArgument, Ident, ItemImpl, Path, PathArguments, parse_quote};

use crate::client::{holder_param, spec_client_ident, transport_param};
use crate::methods::args::ClientName;
use crate::paths::Paths;
use crate::spec::{
    SpecFeature, client_arguments, declaration_check, names_self, path_text, without_arguments,
};

use super::address_const_ident;

#[cfg(test)]
mod tests;

/// The diagnostic for `Self` in an argument of the spec.
const SELF_ARGUMENT: &str = "the client of an implementation is named outside the `impl` block and \
                             cannot use `Self`; write the type instead";

/// The client of one implementation.
pub(super) struct ClientAlias {
    /// The address of the implementation, read from its instance.
    pub(super) address: Expr,
    /// The attribute that keeps the block and its registration to the server half of the crate.
    pub(super) server_gate: Attribute,
    /// The instance and the alias.
    pub(super) items: TokenStream,
}

/// The client named by `name` of the implementation `item` of `spec` at `address`, which is the
/// spec's id if the protocol gave none. There is none without a name, or for a generic block, whose
/// parameters a type beside it could not name and which is an error of its own.
///
/// The items name the spec's client and its descriptor beside the path the block was written with:
/// for `impl specs::Crud<User> for Users` they are `specs::CrudClientAt` and `specs::Crud`, the
/// hidden constant that comes with the trait.
///
/// # Errors
///
/// When an argument of the spec names `Self`.
pub(super) fn client_alias(
    name: Option<&ClientName>,
    spec: &Path,
    item: &ItemImpl,
    address: Option<&Expr>,
    paths: &Paths,
) -> syn::Result<Option<ClientAlias>> {
    let Some(name) = name.filter(|_| item.generics.params.is_empty()) else {
        return Ok(None);
    };
    let (client, arguments) = spec_client(spec)?;
    let instance = instance_ident(&name.ident);
    let spec_instance = paths.core("spec::SpecInstance");
    let instance_items = instance_items(name, &instance, spec, address, paths);
    let alias = alias_items(name, &instance, spec, &client, &arguments);

    Ok(Some(ClientAlias {
        address: parse_quote!(<#instance as #spec_instance>::ADDRESS),
        server_gate: SpecFeature::Server.gate(name.ident.span()),
        items: quote!(#instance_items #alias),
    }))
}

/// The path of the client type `<Trait>ClientAt` of `spec`, and the arguments of the spec, which
/// come first among those of the client.
fn spec_client(spec: &Path) -> syn::Result<(Path, Vec<GenericArgument>)> {
    let mut client = spec.clone();
    let last = client
        .segments
        .last_mut()
        .expect("a parsed path has a segment");
    let arguments = client_arguments(mem::replace(&mut last.arguments, PathArguments::None));

    last.ident = spec_client_ident(&last.ident);

    match arguments
        .iter()
        .find(|argument| names_self(argument.to_token_stream()))
    {
        Some(argument) => Err(syn::Error::new_spanned(argument, SELF_ARGUMENT)),
        None => Ok((client, arguments)),
    }
}

/// The name of the hidden instance type behind the client `name`. A module holds one type `name`, so
/// it holds one of these too.
fn instance_ident(name: &Ident) -> Ident {
    format_ident!("__Upwell{}Instance", name.unraw(), span = Span::call_site())
}

/// The type `instance`, as visible as the client, and its `SpecInstance` impl.
///
/// The address is evaluated in a constant outside the impl, where the user's expression sees what it
/// sees beside the block and no `Self`.
fn instance_items(
    name: &ClientName,
    instance: &Ident,
    spec: &Path,
    address: Option<&Expr>,
    paths: &Paths,
) -> TokenStream {
    let vis = &name.vis;
    let doc = format!(" The implementation that `{}` calls.", name.ident.unraw());
    let spec = without_arguments(spec);
    let spec_instance = paths.core("spec::SpecInstance");
    let descriptor_ty = paths.core("spec::SpecDescriptor");
    let ident = address_const_ident();
    let constant = address.map(|address| quote!(const #ident: &'static str = #address;));
    let address = address.map(|_| quote!(const ADDRESS: &'static str = #ident;));

    quote! {
        #[doc = #doc]
        #[doc(hidden)]
        #[allow(dead_code, non_camel_case_types)]
        #vis struct #instance;

        #[allow(deprecated)]
        const _: () = {
            #constant

            impl #spec_instance for #instance {
                const SPEC: &'static #descriptor_ty = #spec;
                #address
            }
        };
    }
}

/// The alias `name` of the client type `client` of `spec` with the arguments `arguments`, for the
/// implementation `instance`, and the check that the crate declares the features that select the halves.
fn alias_items(
    name: &ClientName,
    instance: &Ident,
    spec: &Path,
    client: &Path,
    arguments: &[GenericArgument],
) -> TokenStream {
    let ClientName { vis, ident } = name;
    let doc = format!(
        " The client of the implementation of the spec `{}` in this module, which calls its \
         operations over a transport.",
        path_text(spec)
    );
    let transport = transport_param();
    let holder = holder_param();
    let gate = SpecFeature::Client.gate(ident.span());
    let feature_check = declaration_check(ident, &[SpecFeature::Server, SpecFeature::Client], &[]);

    quote! {
        #feature_check

        #gate
        #[doc = #doc]
        #[allow(dead_code, deprecated)]
        #vis type #ident<#transport, #holder = #transport> =
            #client<#(#arguments,)* #instance, #transport, #holder>;
    }
}
