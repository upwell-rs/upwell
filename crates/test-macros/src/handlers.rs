//! The test protocol's side of `#[test_handlers]`.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::{ItemImpl, parse_quote};
use upwell_macros_core::extend::{ParseItem, ParseKeyed, ParseMethod};
use upwell_macros_core::methods::{ParseSpecImpl, SpecImplProtocol};
use upwell_macros_core::paths::Paths;
use upwell_macros_core::spec::registration_const_ident;

/// The test protocol's impl-block extension.
///
/// On `impl Spec for T` it adds the routes of the spec to the protocol's registered
/// implementations. On an inherent block it adds nothing to what `#[methods]` does.
#[derive(Default)]
pub struct TestHandlers;

impl ToTokens for TestHandlers {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for TestHandlers {}

impl ParseItem<ItemImpl> for TestHandlers {}

impl ParseMethod for TestHandlers {}

impl ParseSpecImpl for TestHandlers {
    fn spec_impl(&mut self, item: &ItemImpl, paths: &Paths) -> syn::Result<SpecImplProtocol> {
        let Some((_, spec, _)) = &item.trait_ else {
            return Err(syn::Error::new_spanned(
                &item.self_ty,
                "expected a trait impl",
            ));
        };
        let call = paths.plugin("TestSpecCall");
        let spec_impl = paths.plugin("TestSpecImpl");
        let slice = paths.plugin("SPEC_IMPLS");
        let linkme = paths.core("linkme");
        let routes = registration_const_ident(&format_ident!("ROUTES"));
        let subject = &item.self_ty;
        let register = quote! {
            #[#linkme::distributed_slice(#slice)]
            #[linkme(crate = #linkme)]
            #[allow(unsafe_code)]
            static SPEC_IMPL: #spec_impl =
                #spec_impl::new::<#subject>(&<#subject as #spec>::#routes);
        };

        Ok(SpecImplProtocol::new(parse_quote!(#call), register))
    }
}
