//! The base component macro: `ComponentArgs<Ext>` expansion.
//!
//! Declares a system-constructed singleton component — implements `Component`, emits a
//! field-injection factory registered into the `COMPONENTS` slice, and wires providers/handle.
//! `#[component]` is `ComponentArgs<NoExt>`; `#[service]` is `ComponentArgs<Router>` — the same
//! base skeleton plus the RPC service surface the extension appends.
//!
//! The base resolves the component identity (`id`/`name`/`scope`), hands it to the extension
//! via [`ParseItem<ComponentContext>`] (so the extension's output agrees with the component),
//! and defers its eager field-DI assertion when the extension reports the factory may be
//! overridden ([`ComponentExt::defers_factory`] — as a service is, by a `#[handlers]` `#[init]`).

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::{GenericArgument, Ident, ItemStruct, LitStr, PathArguments, Type};

use crate::attr::{ComponentArgs, attrs_named};
use crate::catalog::catalog_entry;
use crate::extend::{ComponentContext, ComponentExt};
use crate::paths::Paths;
use crate::scopes::ScopeList;
use crate::when::{self, Condition};
use crate::{di, handle, inject, provide};

pub fn expand<Ext: ComponentExt>(
    mut args: ComponentArgs<Ext>,
    mut item: ItemStruct,
    paths: &Paths,
) -> syn::Result<TokenStream> {
    let self_ident = item.ident.clone();
    let condition = match when::take(&mut item.attrs)
        .and_then(|whens| Condition::lower(whens, args.scope.as_ref(), paths))
    {
        Ok(condition) => condition,

        Err(error) => return Ok(condition_failed(error, &item)),
    };

    if args.retainable {
        for field in &item.fields {
            if contains_live_slot(&field.ty) {
                return Err(syn::Error::new_spanned(
                    &field.ty,
                    "`retainable` components cannot contain Dep<T>, Cfg<T>, or Live<T> fields",
                ));
            }
        }
    }

    let providers = provide::generate_providers(&self_ident, &args, paths);
    let handle = handle::handle_impl(&self_ident, args.by_value, args.retainable, paths);
    let handle_associated_type = &handle.associated_type;
    let handle_method = &handle.method;
    let injectable = &handle.injectable;
    let provide_impl = di::provide_impl(&self_ident, paths);
    let condition_input = when::component_input(&self_ident, paths);
    let condition_items = &condition.items;

    let id = args
        .id
        .clone()
        .unwrap_or_else(|| LitStr::new(&self_ident.to_string().to_lowercase(), self_ident.span()));
    let name = args
        .name
        .clone()
        .unwrap_or_else(|| LitStr::new(&self_ident.to_string(), self_ident.span()));
    let type_name = LitStr::new(&self_ident.to_string(), self_ident.span());

    let scope_path = args
        .scope
        .as_ref()
        .map(|scope| scope.primary().clone())
        .unwrap_or_else(|| paths.core("scope::Singleton"));
    let declared_scopes = args
        .scope
        .as_ref()
        .map_or_else(|| quote!(&[]), |scope| scope.declared_keys(paths));
    let construction = Construction::lower(&args, paths);
    let registrations_slice = args
        .factory_slice
        .clone()
        .unwrap_or_else(|| inject::registrations_slice_ident(&self_ident));
    let registrations_infra =
        inject::registrations_infrastructure(&self_ident, &registrations_slice, paths);

    let docs = attrs_named(&item.attrs, "doc");
    let catalog = catalog_entry(
        &quote!(#self_ident),
        &self_ident.to_string(),
        "component",
        &quote!(&__UPWELL_COMPONENT),
        paths,
    );

    // Hand the resolved identity to the extension before it emits, so its output (service
    // descriptor, route table, …) names the component consistently.
    let context = ComponentContext {
        ident: self_ident.clone(),
        type_name,
        id: id.clone(),
        name: name.clone(),
        scope: args.scope.clone(),
        docs,
    };
    args.ext.parse_item(&context, paths)?;

    // An explicit `factory = path` replaces the field-injection default; so does
    // `default_factory = false` (the manual case). Otherwise the default is emitted. The
    // eager DI assertion is deferred when the extension allows a later factory override.
    let explicit = args
        .factory
        .as_ref()
        .map(|path| inject::explicit_factory(&self_ident, path, &registrations_slice, paths));
    let emit_default = explicit.is_none() && !args.no_default_factory;
    let factory = inject::field_injection_component(
        &mut item,
        &id,
        &name,
        args.ext.defers_factory(),
        &scope_path,
        &declared_scopes,
        &registrations_slice,
        emit_default,
        &condition.root,
        &construction.policy,
        paths,
    )?;
    let component = paths.core("Component");
    let declared_scope = paths.core("DeclaredScope");

    // A router-class component (a service, a controller) forces the lazy `Wired` graph check
    // at its own definition — a missing dependency provider is an error here, not deferred to
    // an `app!` listing. A router is an app-local protocol entry point, so its providers are
    // visible at its definition.
    let assert_wired = if args.ext.asserts_wired() {
        crate::di::assert_wired(&self_ident, paths)
    } else {
        quote!()
    };

    // The extension's appended surface (nothing for `#[component]`; the service header, RPC
    // slice, and client for `#[service]`).
    let ext = &args.ext;
    let construction_check = &construction.check;

    // The framework-generated surface is server-only (the DI `Component` impl, field-injection
    // factory, `linkme` registration, providers, hooks). It is gated out on wasm; the extension
    // (`#ext`) — e.g. a controller's `AxumRouter` — gates itself, keeping its client struct.
    let base = crate::gate::native_only(quote! {
        #assert_wired

        impl #component for #self_ident {
            #handle_associated_type
            const ID: &'static str = #id;
            const NAME: &'static str = #name;
            #handle_method
        }

        impl #declared_scope for #self_ident {
            type Scope = #scope_path;
        }

        #injectable

        #provide_impl

        #condition_input

        #registrations_infra

        const _: () = {
            #condition_items

            #construction_check

            #factory

            #catalog

            #explicit

            #providers
        };
    });

    Ok(quote! {
        // The user's own type is kept on every target — they may legitimately use it in a wasm
        // build. Only the framework wiring above is server-gated; `dead_code` is allowed on wasm,
        // where that wiring (the sole user of some fields) is absent.
        #[cfg_attr(target_family = "wasm", allow(dead_code))]
        #item

        #base

        #ext
    })
}

/// The lowered `eager` key: the descriptor's construction policy, and for an eager
/// component a compile-time check that each of its scopes lies below the root.
struct Construction {
    policy: TokenStream,
    check: TokenStream,
}

impl Construction {
    fn lower<Ext: ComponentExt>(args: &ComponentArgs<Ext>, paths: &Paths) -> Self {
        let policy = paths.core("ScopedConstruction");
        let scopes = args
            .scope
            .as_ref()
            .map(ScopeList::paths)
            .unwrap_or_default();

        if let Some(context) = &args.context {
            return Self {
                policy: quote_spanned!(context.span()=> #policy::Context),
                check: below_root(
                    context,
                    scopes,
                    "a context value lives only in scopes below the root: it is seeded into \
                     scope instances, and the root and the transient scope open none",
                    paths,
                ),
            };
        }

        let Some(eager) = &args.eager else {
            return Self {
                policy: quote!(#policy::OnDemand),
                check: quote!(),
            };
        };

        Self {
            policy: quote_spanned!(eager.span()=> #policy::Eager),
            check: below_root(
                eager,
                scopes,
                "`eager` applies only to scopes below the root: a singleton is built when \
                 the application starts and a transient on every resolution",
                paths,
            ),
        }
    }
}

/// A compile-time check, spanned at `keyword`, that each of `scopes` lies below the root.
fn below_root(keyword: &Ident, scopes: &[syn::Path], message: &str, paths: &Paths) -> TokenStream {
    let scope_trait = paths.core("Scope");
    let checks = scopes.iter().map(|scope_path| {
        quote_spanned! {keyword.span()=>
            const _: () = ::core::assert!(
                !<#scope_path as #scope_trait>::IS_TRANSIENT
                    && <#scope_path as #scope_trait>::RANK != ::core::primitive::u8::MAX,
                #message,
            );
        }
    });

    quote!(#(#checks)*)
}

/// Reports a malformed `#[when]` while keeping the item, so its lowered `#[when]` markers still
/// use the attribute import and the error is not buried under unused-import warnings.
fn condition_failed(error: syn::Error, item: &ItemStruct) -> TokenStream {
    let error = error.into_compile_error();

    quote! {
        #error

        #item
    }
}

fn contains_live_slot(ty: &Type) -> bool {
    match ty {
        Type::Path(path) => path.path.segments.iter().any(|segment| {
            matches!(segment.ident.to_string().as_str(), "Dep" | "Cfg" | "Live")
                || match &segment.arguments {
                    PathArguments::AngleBracketed(arguments) => arguments.args.iter().any(|arg| {
                        matches!(arg, GenericArgument::Type(inner) if contains_live_slot(inner))
                    }),
                    _ => false,
                }
        }),
        Type::Array(array) => contains_live_slot(&array.elem),
        Type::Group(group) => contains_live_slot(&group.elem),
        Type::Paren(paren) => contains_live_slot(&paren.elem),
        Type::Reference(reference) => contains_live_slot(&reference.elem),
        Type::Slice(slice) => contains_live_slot(&slice.elem),
        Type::Tuple(tuple) => tuple.elems.iter().any(contains_live_slot),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
