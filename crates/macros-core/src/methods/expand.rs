//! The expansion of an impl block: the inherent state machine, and the dispatch of a trait impl
//! to its own.

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Ident, ImplItem, ItemImpl, LitStr, Type};

use crate::client::ClientMethod;
use crate::errors::combine_errors;
use crate::extend::{ParseItem, ParseMethod};
use crate::hook::{self, HookInfo};
use crate::inject::registrations_slice_ident;
use crate::paths::Paths;

use super::factory::FactoryClaims;
use super::{MethodArgs, ParseSpecImpl, init, recipe, self_ty_ident, spec_impl};

#[cfg(test)]
mod tests;

/// What the walk over the methods of an inherent block claims.
#[derive(Default)]
struct Claims {
    factories: FactoryClaims,
    hooks: Vec<HookInfo>,
    client_methods: Vec<ClientMethod>,
}

/// Expands an impl-block macro: runs the extension state machine over `item`, emitting the
/// base output (the `#[init]` factory, transition recipes and `#[hook]` registrations) with the extension's
/// contribution appended.
///
/// A trait impl, `#[handlers] impl Spec for T`, goes through [`ParseSpecImpl`] instead: the block
/// is emitted unchanged but for its methods with context parameters, and the implementation is
/// registered with the protocol and in the descriptor catalog. Its client comes beside it, if
/// `client = ..` names one.
pub fn expand<Ext>(
    mut args: MethodArgs<Ext>,
    mut item: ItemImpl,
    paths: &Paths,
) -> syn::Result<TokenStream>
where
    Ext: ParseItem<ItemImpl> + ParseMethod + ParseSpecImpl + ToTokens,
{
    if let Some((_, spec, _)) = &item.trait_ {
        let spec = spec.clone();

        return Ok(spec_impl::expand(args, &spec, item, paths));
    }

    if let Some(client) = &args.client {
        return Err(syn::Error::new(
            client.ident.span(),
            "`client` names the client of a spec impl, and this block implements no spec",
        ));
    }

    let self_ty = (*item.self_ty).clone();
    let self_ident = self_ty_ident(&self_ty)?;

    // Phase 2: a first pass over the whole impl, so the extension can capture context (the
    // self type, name, and resolved paths) before the per-method walk.
    args.ext.parse_item(&item, paths)?;

    let mut claims = claim_methods(&mut args.ext, &mut item, &self_ident)?;

    if let Some(errors) = combine_errors(claims.factories.errors.drain(..)) {
        let errors = errors.into_compile_error();

        return Ok(quote! {
            #errors

            #item
        });
    }

    let registrations_slice = args
        .factory_slice
        .unwrap_or_else(|| registrations_slice_ident(&self_ident));
    let registrations =
        registration_items(&self_ty, &self_ident, &registrations_slice, &claims, paths);

    // The framework owns the generated (transport-generic) client: emit the capability-partitioned
    // methods from the hints the extension contributed.
    let client_ident = crate::client::client_ident(&self_ident);
    let client = crate::client::generate_client(&client_ident, &claims.client_methods, paths);

    // The extension may emit extra client-side tokens (a target-specific binding, wire-type
    // assertions, …) — emitted ungated after `#client`; the extension owns their content and any
    // gating, so the framework core stays target-agnostic.
    let extra_client = args
        .ext
        .extra_client_tokens(&client_ident, &claims.client_methods, paths);

    // Phase 4: the extension emits its own accumulated contribution, appended after the base.
    let ext = &args.ext;

    // The server surface — the user's `impl` (its handler bodies), the `#[init]` factory, the
    // hooks, and the extension's route table/registration — is gated out on wasm; only the generated
    // client (`#client`) is transport-generic and survives there.
    let server = crate::gate::native_only(quote! {
        #item

        #registrations

        #ext
    });

    Ok(quote! {
        #server

        #client

        #extra_client
    })
}

/// Walks the methods of an inherent block: the base claims `#[hook]` and the factory markers
/// (stripping them); everything else is offered to the extension's per-method pass, which may
/// return a client-method hint the framework will emit into the generated client.
fn claim_methods<Ext: ParseMethod>(
    ext: &mut Ext,
    item: &mut ItemImpl,
    self_ident: &Ident,
) -> syn::Result<Claims> {
    let mut claims = Claims::default();

    for impl_item in &mut item.items {
        let ImplItem::Fn(method) = impl_item else {
            continue;
        };

        if claims.factories.claim(method, self_ident) {
            continue;
        }

        if let Some(pos) = method.attrs.iter().position(|a| a.path().is_ident("hook")) {
            let attr = method.attrs.remove(pos);
            let hook_attr = hook::parse_hook_attr(&attr)?;

            claims.hooks.push(hook::parse_hook(method, hook_attr)?);

            continue;
        }

        // Phase 3: the extension inspects (and may claim) the method, optionally returning a
        // client-method hint as a byproduct.
        if let Some(client) = ext.parse_method(method)? {
            claims.client_methods.push(client);
        }
    }

    Ok(claims)
}

/// The base's registrations for what `claims` holds: the `#[init]` factory, the transition
/// recipes and the hooks.
fn registration_items(
    self_ty: &Type,
    self_ident: &Ident,
    registrations_slice: &Ident,
    claims: &Claims,
    paths: &Paths,
) -> TokenStream {
    let self_name = LitStr::new(&self_ident.to_string(), self_ident.span());
    let (marker, component) = match &claims.factories.init {
        Some(info) => init::generate_init(self_ty, &self_name, registrations_slice, info, paths),
        None => (quote!(), quote!()),
    };
    let (recipe_wrappers, recipe_registrations): (Vec<_>, Vec<_>) = claims
        .factories
        .recipes
        .iter()
        .map(|recipe| recipe::generate(self_ty, registrations_slice, recipe, paths))
        .unzip();
    let hook_tokens = claims.hooks.iter().enumerate().map(|(index, info)| {
        hook::generate_hook(self_ty, &self_name, registrations_slice, info, index, paths)
    });

    quote! {
        #marker

        #(#recipe_wrappers)*

        const _: () = {
            #component

            #(#recipe_registrations)*

            #(#hook_tokens)*
        };
    }
}
