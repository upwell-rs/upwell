//! The test protocol's side of `#[test_spec]`.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::ext::IdentExt as _;
use syn::{FnArg, ItemTrait, ReturnType, Signature, TraitItemFn, Type, parse_quote};
use upwell_macros_core::attr::result_type_args;
use upwell_macros_core::client::{Capability, ClientMethod};
use upwell_macros_core::extend::ParseKeyed;
use upwell_macros_core::paths::Paths;
use upwell_macros_core::spec::{ParseSpecMethod, SpecContext, SpecOp, SpecProtocol};

/// The test protocol's spec extension: it claims every `async fn` as a unary operation.
#[derive(Default)]
pub struct TestSpec;

impl ToTokens for TestSpec {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for TestSpec {}

impl ParseSpecMethod for TestSpec {
    fn spec_context(&self, _item: &ItemTrait, paths: &Paths) -> syn::Result<SpecProtocol> {
        let call = paths.plugin("TestSpecCall");
        let routes = paths.plugin("TestRoutes");

        Ok(SpecProtocol::new(
            parse_quote!("test"),
            parse_quote!(#call),
            (parse_quote!(ROUTES), parse_quote!(#routes<Self>)),
        ))
    }

    fn parse_spec_method(
        &mut self,
        method: &mut TraitItemFn,
        cx: &SpecContext,
    ) -> syn::Result<Option<SpecOp>> {
        if method.sig.asyncness.is_none() {
            return Ok(None);
        }

        let types = OpTypes::of(&method.sig);
        let route = route(&method.sig, &types, cx);
        let OpTypes {
            params,
            output,
            error,
            ..
        } = &types;
        let client = client_method(&method.sig, &types, cx);
        let op = SpecOp::new(client, Capability::Unary.into())
            .with_input(quote!((#(#params,)*)))
            .with_output(quote!(#output))
            .with_error(quote!(#error))
            .with_route(route);

        Ok(Some(op))
    }
}

/// The types an operation carries, read from its signature.
struct OpTypes {
    params: Vec<Type>,
    output: Type,
    error: Type,
    fallible: bool,
}

impl OpTypes {
    /// The parameter types of `sig`, and the two sides of its result. An operation that does not
    /// return a `Result<T, E>` cannot fail.
    fn of(sig: &Signature) -> Self {
        let params = sig
            .inputs
            .iter()
            .filter_map(|arg| match arg {
                FnArg::Receiver(_) => None,
                FnArg::Typed(arg) => Some(arg.ty.as_ref().clone()),
            })
            .collect();

        if let Some((output, Some(error))) = result_type_args(&sig.output) {
            return Self {
                params,
                output,
                error,
                fallible: true,
            };
        }

        Self {
            params,
            output: match &sig.output {
                ReturnType::Default => parse_quote!(()),
                ReturnType::Type(_, output) => output.as_ref().clone(),
            },
            error: parse_quote!(::core::convert::Infallible),
            fallible: false,
        }
    }
}

/// The operation's route: it takes the parameters out of the message, calls the bridge and
/// answers with a `Result`, also for an operation that cannot fail.
fn route(sig: &Signature, types: &OpTypes, cx: &SpecContext) -> TokenStream {
    let op_route = cx.paths.plugin("TestOpRoute");
    let message = cx.paths.plugin("TestMessage");
    let trait_ident = &cx.trait_ident;
    let name = sig.ident.unraw().to_string();
    let bridge = format_ident!("__upwell_call_{}", sig.ident.unraw());
    let OpTypes {
        params,
        output,
        error,
        fallible,
    } = types;
    let args: Vec<_> = (0..params.len())
        .map(|index| format_ident!("arg{index}"))
        .collect();
    let call = quote!(<Self as #trait_ident>::#bridge(spec, cx #(, #args)*).await);
    let reply = if *fallible {
        call
    } else {
        quote!(::core::result::Result::<#output, #error>::Ok(#call))
    };

    quote! {
        #op_route::new(#name, |spec, cx, input| {
            ::std::boxed::Box::pin(async move {
                let (#(#args,)*) = input.take::<(#(#params,)*)>()?;

                ::core::result::Result::Ok(#message::new(#reply))
            })
        })
    }
}

/// The client method of the operation: it sends the parameters as one tuple.
fn client_method(sig: &Signature, types: &OpTypes, cx: &SpecContext) -> ClientMethod {
    let OpTypes {
        params,
        output,
        error,
        ..
    } = types;

    ClientMethod {
        ident: sig.ident.clone(),
        path: format!("{}.{}", cx.trait_ident, sig.ident.unraw()),
        capability: Capability::Unary,
        request: Some(parse_quote!((#(#params,)*))),
        encode_as: None,
        req_item: None,
        resp_item: None,
        response: output.clone(),
        error_ty: Some(quote!(#error)),
        extra_args: Vec::new(),
        request_envelope: None,
        request_builder: None,
        response_envelope: None,
        response_mapper: None,
        override_bounds: None,
        override_ret: None,
        override_body: None,
        trailing_args: Vec::new(),
        attrs: Vec::new(),
    }
}
