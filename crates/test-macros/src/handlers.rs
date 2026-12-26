//! The test protocol's side of `#[test_handlers]`.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use syn::parse::ParseStream;
use syn::spanned::Spanned as _;
use syn::{Attribute, Expr, ExprLit, Ident, ItemImpl, Lit, PatType, Token, Type, parse_quote};
use upwell_macros_core::attr::first_type_arg;
use upwell_macros_core::di;
use upwell_macros_core::extend::{ParseItem, ParseKeyed, ParseMethod};
use upwell_macros_core::methods::{
    ContextParam, ContextResolution, ParseSpecImpl, SpecImplProtocol, address_const_ident,
};
use upwell_macros_core::paths::Paths;
use upwell_macros_core::spec::{call_context_ident, registration_const_ident};

use crate::spec::protocol_name;

/// The argument of a spec impl block that gives the implementation its address.
const ID: &str = "id";

/// The test protocol's impl-block extension.
///
/// On `impl Spec for T` it adds the routes of the spec to the protocol's registered
/// implementations, under the address `id = ".."`, which may also be the path of a constant, or
/// under the spec's id. A parameter of the type `Inject<H>`, or one marked `#[context]`, is resolved
/// from the request scope of the call. On an inherent block it adds nothing to what `#[methods]`
/// does.
#[derive(Default)]
pub struct TestHandlers {
    id: Option<Expr>,
}

impl ToTokens for TestHandlers {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for TestHandlers {
    fn parse_keyed(&mut self, key: &Ident, input: ParseStream) -> syn::Result<bool> {
        if key != ID {
            return Ok(false);
        }

        input.parse::<Token![=]>()?;

        if self.id.replace(parse_id(input)?).is_some() {
            return Err(syn::Error::new(key.span(), "duplicate `id` argument"));
        }

        Ok(true)
    }

    fn expected_keys() -> &'static [&'static str] {
        &[ID]
    }
}

impl ParseItem<ItemImpl> for TestHandlers {
    fn parse_item(&mut self, _item: &ItemImpl, _paths: &Paths) -> syn::Result<()> {
        match &self.id {
            Some(id) => Err(syn::Error::new_spanned(
                id,
                "`id` is the address of a spec impl, and this block implements no spec",
            )),
            None => Ok(()),
        }
    }
}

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
        let address = address_const_ident();
        let register = quote! {
            #[#linkme::distributed_slice(#slice)]
            #[linkme(crate = #linkme)]
            #[allow(unsafe_code)]
            static __UPWELL_SPEC_IMPL: #spec_impl =
                #spec_impl::new::<#subject>(&<#subject as #spec>::#routes, #address);
        };

        let protocol = SpecImplProtocol::new(protocol_name(), parse_quote!(#call), register);

        Ok(match self.id.take() {
            Some(id) => protocol.with_address(id),
            None => protocol,
        })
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

/// Parses the value of [`ID`]: a string literal or the path of a constant.
fn parse_id(input: ParseStream) -> syn::Result<Expr> {
    let id: Expr = input.parse()?;

    if names_text(&id) {
        return Ok(id);
    }

    Err(syn::Error::new_spanned(
        id,
        "expected a string literal or the path of a `&'static str` constant",
    ))
}

/// Whether `id` is a string literal or a path, also as a fragment of a declarative macro.
fn names_text(id: &Expr) -> bool {
    match id {
        Expr::Group(group) => names_text(&group.expr),
        Expr::Path(_)
        | Expr::Lit(ExprLit {
            lit: Lit::Str(_), ..
        }) => true,
        _ => false,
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
