//! The per-type registration plumbing every component and recipe macro shares: the merged
//! `{Type}Registrations` slice, its accessor impls, and appending factories and hooks to it.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::{Ident, Path, Type};

use crate::catalog::Catalogued;
use crate::paths::Paths;

/// What a type registers: it selects the descriptor type and the `Registration` variant.
#[derive(Clone, Copy)]
pub(crate) enum RegistrationKind {
    /// A `ComponentFactoryDescriptor`.
    Factory,
    /// A `HookDescriptor`.
    Hook,
}

impl RegistrationKind {
    fn descriptor_ty(self, paths: &Paths) -> Path {
        match self {
            Self::Factory => paths.core("ComponentFactoryDescriptor"),
            Self::Hook => paths.core("HookDescriptor"),
        }
    }

    fn variant(self) -> Ident {
        match self {
            Self::Factory => format_ident!("Factory"),
            Self::Hook => format_ident!("Hook"),
        }
    }
}

/// The method that a catalogued registration comes from.
#[derive(Clone, Copy)]
pub(crate) struct RegisteringMethod<'a> {
    /// The type the method belongs to, which the descriptor describes.
    pub self_ty: &'a Type,
    /// The bare name of that type, as the catalog shows it.
    pub subject_name: &'a str,
    /// The method's name, whose position is the entry's contributor.
    pub ident: &'a Ident,
}

/// The per-type registration slice identifier, `{Type}Registrations` — the merged `linkme` slice
/// holding both factory and hook entries (as `Registration`). Declared by `#[component]` /
/// `#[service]`; each `#[init]` / `factory = ..` / `#[hook]` appends to it. One slice (one linker
/// section) per component instead of two. Unused on the `inventory` backend, which keys separate
/// `DescriptorFor<Type, _>` buckets by owner type + descriptor kind.
pub fn registrations_slice_ident(self_ident: &syn::Ident) -> syn::Ident {
    format_ident!("{}Registrations", self_ident)
}

/// Declares the per-type registration infrastructure: the `ComponentFactories` / `ComponentHooks`
/// accessor impls (returning `&'static [T]`), plus either the merged `{Type}Registrations` `linkme`
/// slice or the two `inventory` collections — chosen by the active backend
/// ([`backend::dual_backend`](crate::backend::dual_backend)).
///
/// Neither backend can hand back a borrowed typed slice directly (the `linkme` slice is a mixed
/// `[Registration]` enum; the `inventory` collection is a linked list), so each accessor materializes
/// its kind's entries into a per-type `OnceLock<Vec<_>>` cache — built once at app build, when the
/// registry reads these — and returns `.as_slice()`, preserving the `&'static [T]` contract.
pub fn registrations_infrastructure(
    self_ident: &syn::Ident,
    slice: &syn::Ident,
    paths: &Paths,
) -> TokenStream {
    let component_factories = paths.core("ComponentFactories");
    let component_hooks = paths.core("ComponentHooks");
    let component_factory_descriptor = paths.core("ComponentFactoryDescriptor");
    let hook_descriptor = paths.core("HookDescriptor");
    let registration = paths.core("Registration");
    let descriptor_for = paths.core("DescriptorFor");
    let distributed_slice = paths.core("linkme::distributed_slice");
    let linkme_crate = paths.core("linkme");
    let inventory = paths.core("inventory");

    let factory_registry = crate::backend::registry_for_impl(
        quote!(#self_ident),
        quote!(#component_factory_descriptor),
        paths,
    );
    let hook_registry =
        crate::backend::registry_for_impl(quote!(#self_ident), quote!(#hook_descriptor), paths);

    let inventory_tokens = quote! {
        #factory_registry
        #hook_registry

        impl #component_factories for #self_ident {
            fn factories() -> &'static [#component_factory_descriptor] {
                static CACHE: ::std::sync::OnceLock<::std::vec::Vec<#component_factory_descriptor>> =
                    ::std::sync::OnceLock::new();

                CACHE
                    .get_or_init(|| {
                        #inventory::iter::<#descriptor_for<#self_ident, #component_factory_descriptor>>
                            .into_iter()
                            .map(|__entry| **__entry)
                            .collect()
                    })
                    .as_slice()
            }
        }

        impl #component_hooks for #self_ident {
            fn hooks() -> &'static [#hook_descriptor] {
                static CACHE: ::std::sync::OnceLock<::std::vec::Vec<#hook_descriptor>> =
                    ::std::sync::OnceLock::new();

                CACHE
                    .get_or_init(|| {
                        let mut __hooks: ::std::vec::Vec<#hook_descriptor> =
                            #inventory::iter::<#descriptor_for<#self_ident, #hook_descriptor>>
                                .into_iter()
                                .map(|__entry| **__entry)
                                .collect();
                        __hooks.sort_by_key(|__hook| __hook.ordinal);
                        __hooks
                    })
                    .as_slice()
            }
        }
    };

    let linkme_tokens = quote! {
        #[#distributed_slice]
        #[linkme(crate = #linkme_crate)]
        #[allow(unsafe_code)]
        #[allow(non_upper_case_globals)]
        pub static #slice: [#registration];

        impl #component_factories for #self_ident {
            fn factories() -> &'static [#component_factory_descriptor] {
                static CACHE: ::std::sync::OnceLock<::std::vec::Vec<#component_factory_descriptor>> =
                    ::std::sync::OnceLock::new();

                CACHE
                    .get_or_init(|| {
                        #slice
                            .iter()
                            .filter_map(#registration::as_factory)
                            .copied()
                            .collect()
                    })
                    .as_slice()
            }
        }

        impl #component_hooks for #self_ident {
            fn hooks() -> &'static [#hook_descriptor] {
                static CACHE: ::std::sync::OnceLock<::std::vec::Vec<#hook_descriptor>> =
                    ::std::sync::OnceLock::new();

                CACHE
                    .get_or_init(|| {
                        let mut __hooks: ::std::vec::Vec<#hook_descriptor> = #slice
                            .iter()
                            .filter_map(#registration::as_hook)
                            .copied()
                            .collect();
                        __hooks.sort_by_key(|__hook| __hook.ordinal);
                        __hooks
                    })
                    .as_slice()
            }
        }
    };

    crate::backend::dual_backend(inventory_tokens, linkme_tokens)
}

/// Appends `factory`, a `ComponentFactoryDescriptor` literal, to `self_ty`'s registrations:
/// an `inventory` submission, or a `static` named `name` in its `linkme` slice.
pub fn register_factory(
    self_ty: &impl ToTokens,
    registrations_slice: &syn::Ident,
    name: &syn::Ident,
    factory: &TokenStream,
    paths: &Paths,
) -> TokenStream {
    register(
        self_ty,
        registrations_slice,
        name,
        RegistrationKind::Factory,
        factory,
        paths,
    )
}

/// Appends `literal`, a descriptor of `kind`, to the registrations of the type of `method` as
/// [`register_factory`] does, and catalogues it under that type with `method` as its contributor.
pub(crate) fn register_catalogued(
    method: RegisteringMethod<'_>,
    registrations_slice: &Ident,
    name: &Ident,
    kind: RegistrationKind,
    literal: TokenStream,
    paths: &Paths,
) -> TokenStream {
    let self_ty = method.self_ty;
    let Catalogued { descriptor, items } = Catalogued::new(
        &quote!(#self_ty),
        method.subject_name,
        method.ident.span(),
        &format_ident!("{name}_DESCRIPTOR"),
        &kind.descriptor_ty(paths),
        literal,
        paths,
    );
    let register = register(self_ty, registrations_slice, name, kind, &descriptor, paths);

    quote! {
        #items

        #register
    }
}

/// Appends `descriptor`, an expression for a descriptor of `kind`, to `self_ty`'s registrations
/// on the active backend.
fn register(
    self_ty: &impl ToTokens,
    registrations_slice: &Ident,
    name: &Ident,
    kind: RegistrationKind,
    descriptor: &TokenStream,
    paths: &Paths,
) -> TokenStream {
    let descriptor_ty = kind.descriptor_ty(paths);
    let variant = kind.variant();
    let distributed_slice = paths.core("linkme::distributed_slice");
    let linkme_crate = paths.core("linkme");
    let inventory = paths.core("inventory");
    let registration = paths.core("Registration");
    let descriptor_for = paths.core("DescriptorFor");

    crate::backend::dual_backend(
        quote! {
            #inventory::submit! {
                #descriptor_for::<#self_ty, #descriptor_ty>::new(#descriptor)
            }
        },
        quote! {
            #[#distributed_slice(#registrations_slice)]
            #[linkme(crate = #linkme_crate)]
            #[allow(unsafe_code)]
            static #name: #registration = #registration::#variant(#descriptor);
        },
    )
}
