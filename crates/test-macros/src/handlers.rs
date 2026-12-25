//! The test protocol's side of `#[test_handlers]`.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use syn::spanned::Spanned as _;
use syn::{Attribute, ItemImpl, LitStr, PatType, Type, parse_quote};
use upwell_macros_core::attr::first_type_arg;
use upwell_macros_core::di;
use upwell_macros_core::extend::{ParseItem, ParseKeyed, ParseMethod};
use upwell_macros_core::methods::{
    ContextParam, ContextResolution, ParseSpecImpl, SpecImplProtocol,
};
use upwell_macros_core::paths::Paths;
use upwell_macros_core::spec::{call_context_ident, registration_const_ident};

use crate::spec::PROTOCOL;

/// The test protocol's impl-block extension.
///
/// On `impl Spec for T` it adds the routes of the spec to the protocol's registered
/// implementations. A parameter of the type `Inject<H>`, or one marked `#[context]`, is resolved from
/// the request scope of the call. On an inherent block it adds nothing to what `#[methods]` does.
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

        Ok(SpecImplProtocol::new(
            LitStr::new(PROTOCOL, Span::call_site()),
            parse_quote!(#call),
            register,
        ))
    }

    fn context_param(&mut self, arg: &PatType, paths: &Paths) -> syn::Result<Option<ContextParam>> {
        let mut arg = arg.clone();
        let marked = take_marker(&mut arg.attrs)?;
        let injected = first_type_arg(&arg.ty, "Inject");

        if !marked && injected.is_none() {
            return Ok(None);
        }

        Ok(Some(resolved_param(arg, injected.as_ref(), paths)))
    }
}

/// The context parameter `arg`, resolved as its own type, or as the type `H` of `Inject<H>` that
/// `injected` holds.
fn resolved_param(arg: PatType, injected: Option<&Type>, paths: &Paths) -> ContextParam {
    let inject = paths.plugin("Inject");
    let current = paths.core("context::Current");
    let handle = injected.unwrap_or(&arg.ty);
    let call = call_context_ident();
    let span = Span::call_site().located_at(handle.span());
    let from_call = quote_spanned!(span=> #call.context::<#handle>().await);
    let from_ambient = quote_spanned!(span=> #current::<#handle>::new().get().await);
    let assertion = di::assert_parameters(&[handle], paths);
    let resolution = if injected.is_some() {
        ContextResolution {
            from_call: quote!(#inject(#from_call)),
            from_ambient: quote!(#from_ambient.map(#inject)),
        }
    } else {
        ContextResolution {
            from_call,
            from_ambient,
        }
    };

    ContextParam::new(arg, resolution).with_assertion(assertion)
}

/// Removes the `#[context]` marker from the attributes of a parameter, and says whether there was
/// one.
fn take_marker(attrs: &mut Vec<Attribute>) -> syn::Result<bool> {
    let Some(index) = attrs
        .iter()
        .position(|attr| attr.path().is_ident("context"))
    else {
        return Ok(false);
    };

    attrs.remove(index).meta.require_path_only()?;

    Ok(true)
}
