//! The marker type of an operation, as the module of its spec defines it.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Generics, Ident, Visibility};

use super::generics::{phantom, unbounded};
use super::operation::ClaimedOp;

#[cfg(test)]
mod tests;

/// The marker type `marker` of the operation `op` of the spec `trait_name`, which has the parameters
/// `generics`, with the visibility `vis`.
///
/// A marker is `Clone`, `Copy`, `Debug` and `Default`. One with parameters has impls that ask nothing
/// of them, which a derive would. Nothing here names a path of the trait's module.
pub(super) fn definition(
    op: &ClaimedOp,
    marker: &Ident,
    trait_name: &Ident,
    generics: &Generics,
    vis: &Visibility,
) -> TokenStream {
    let cfgs = &op.cfgs;
    let doc = format!(" The `{}` operation of `{trait_name}`.", op.name());

    if generics.params.is_empty() {
        return quote! {
            #(#cfgs)*
            #[doc = #doc]
            #[derive(
                ::core::clone::Clone,
                ::core::marker::Copy,
                ::core::fmt::Debug,
                ::core::default::Default,
            )]
            #[allow(dead_code)]
            #vis struct #marker;
        };
    }

    let generics = unbounded(generics);
    let phantom = phantom(&generics);
    let name = marker.to_string();
    let (impl_generics, ty_generics, _) = generics.split_for_impl();

    quote! {
        #(#cfgs)*
        #[doc = #doc]
        #[allow(dead_code)]
        #vis struct #marker #generics(#phantom);

        #(#cfgs)*
        impl #impl_generics ::core::clone::Clone for self::#marker #ty_generics {
            fn clone(&self) -> Self {
                *self
            }
        }

        #(#cfgs)*
        impl #impl_generics ::core::marker::Copy for self::#marker #ty_generics {}

        #(#cfgs)*
        impl #impl_generics ::core::fmt::Debug for self::#marker #ty_generics {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.write_str(#name)
            }
        }

        #(#cfgs)*
        impl #impl_generics ::core::default::Default for self::#marker #ty_generics {
            fn default() -> Self {
                Self(::core::marker::PhantomData)
            }
        }
    }
}
