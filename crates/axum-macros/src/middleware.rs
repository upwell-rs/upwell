//! The static description of the DI-backed middleware a `middleware = [..]` argument layers,
//! which preparation walks from to find what that middleware reaches.

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::Path;
use upwell_macros_core::paths::Paths;

/// A `&'static [TypeDescriptor]` of `middleware`, in declaration order.
pub(crate) fn descriptors(middleware: &[Path], paths: &Paths) -> TokenStream {
    let type_descriptor = paths.core("TypeDescriptor");
    let descriptors = middleware.iter().map(|mw| {
        let name = mw.to_token_stream().to_string();

        quote!(#type_descriptor::of::<#mw>(#name))
    });

    quote!(&[#(#descriptors),*])
}

#[cfg(test)]
mod tests;
