//! The test protocol's side of `#[test_spec]`.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::ext::IdentExt as _;
use syn::{
    Expr, FnArg, Ident, ItemTrait, Meta, PatType, Signature, TraitItemFn, Type, parse_quote,
};
use upwell_macros_core::attr::{output_type, result_type_args};
use upwell_macros_core::client::{Capability, ClientMethod};
use upwell_macros_core::extend::ParseKeyed;
use upwell_macros_core::paths::Paths;
use upwell_macros_core::spec::{
    ParseSpecMethod, SpecContext, SpecOp, SpecProtocol, SpecShape, bridge_ident, marker_ident,
};

/// The attribute that gives an operation a dispatch.
const AUDITED: &str = "audited";

/// The test protocol's spec extension: it claims every `async fn` as a unary operation.
///
/// The bridge of an `#[audited]` operation records the call in the call context and then calls
/// the operation; with `#[audited(expr)]` it answers with `expr` instead.
///
/// `#[shape(..)]` on an operation, with a variant of [`SpecShape`], describes it with another
/// shape. It is still routed and called as a unary operation.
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

        let shape = take_shape(method)?;
        let marker = marker_ident(&method.sig.ident)?;
        let dispatch = take_dispatch(method, cx)?;
        let types = OpTypes::of(&method.sig);
        let OpTypes {
            params,
            output,
            error,
            ..
        } = &types;
        let client = client_method(&method.sig, &types, cx);
        let path = &client.path;
        let route = route(&method.sig, &types, path, cx);
        let op_impls = quote! {
            #[allow(dead_code)]
            impl #marker {
                pub const PATH: &'static str = #path;
            }
        };
        let op = SpecOp::new(client, shape)
            .with_op_impls(op_impls)
            .with_input(quote!((#(#params,)*)))
            .with_output(quote!(#output))
            .with_error(quote!(#error))
            .with_dispatch(dispatch.unwrap_or_default())
            .with_route(route);

        Ok(Some(op))
    }
}

/// Strips the `#[audited]` attribute of `method` and returns the dispatch it stands for.
fn take_dispatch(method: &mut TraitItemFn, cx: &SpecContext) -> syn::Result<Option<TokenStream>> {
    let audited = method
        .attrs
        .iter()
        .position(|attr| attr.path().is_ident(AUDITED));
    let Some(attr) = audited.map(|index| method.attrs.remove(index)) else {
        return Ok(None);
    };
    let trait_ident = &cx.trait_ident;
    let ident = &method.sig.ident;
    let name = ident.unraw().to_string();
    let params: Vec<_> = method
        .sig
        .inputs
        .iter()
        .filter_map(typed)
        .map(|arg| arg.pat.as_ref())
        .collect();
    let answer = match &attr.meta {
        Meta::Path(_) => None,
        _ => Some(attr.parse_args::<Expr>()?),
    };

    let Some(answer) = answer else {
        return Ok(Some(quote! {
            cx.audit(::std::format!("{}{:?}", #name, (#(&#params,)*))).await;

            <Self as #trait_ident>::#ident(self #(, #params)*).await
        }));
    };

    Ok(Some(quote! {
        cx.audit(::std::string::String::from(#name)).await;

        #answer
    }))
}

/// A parameter after `&self`.
fn typed(arg: &FnArg) -> Option<&PatType> {
    match arg {
        FnArg::Receiver(_) => None,
        FnArg::Typed(arg) => Some(arg),
    }
}

/// The shape `#[shape(..)]` gives the operation, or `Unary` without it. The attribute is removed.
fn take_shape(method: &mut TraitItemFn) -> syn::Result<SpecShape> {
    let Some(index) = method
        .attrs
        .iter()
        .position(|attr| attr.path().is_ident("shape"))
    else {
        return Ok(SpecShape::Unary);
    };
    let shape: Ident = method.attrs.remove(index).parse_args()?;

    match shape.to_string().as_str() {
        "Unary" => Ok(SpecShape::Unary),
        "ServerStreaming" => Ok(SpecShape::ServerStreaming),
        "ClientStreaming" => Ok(SpecShape::ClientStreaming),
        "Bidi" => Ok(SpecShape::Bidi),
        "Message" => Ok(SpecShape::Message),
        _ => Err(syn::Error::new(shape.span(), "unknown shape")),
    }
}

/// The types an operation carries, read from its signature.
struct OpTypes<'a> {
    params: Vec<&'a Type>,
    output: Type,
    error: Type,
    fallible: bool,
}

impl<'a> OpTypes<'a> {
    /// The parameter types of `sig`, and the two sides of its result. An operation that does not
    /// return a `Result<T, E>` cannot fail.
    fn of(sig: &'a Signature) -> Self {
        let params = sig
            .inputs
            .iter()
            .filter_map(typed)
            .map(|arg| arg.ty.as_ref())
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
            output: output_type(&sig.output),
            error: parse_quote!(::core::convert::Infallible),
            fallible: false,
        }
    }
}

/// The operation's route: it takes the parameters out of the message, calls the bridge and
/// answers with a `Result`, also for an operation that cannot fail. Clients call it at `path`.
fn route(sig: &Signature, types: &OpTypes<'_>, path: &str, cx: &SpecContext) -> TokenStream {
    let op_route = cx.paths.plugin("TestOpRoute");
    let message = cx.paths.plugin("TestMessage");
    let trait_ident = &cx.trait_ident;
    let name = sig.ident.unraw().to_string();
    let bridge = bridge_ident(&sig.ident);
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

                ::core::result::Result::Ok(#message::answer(#reply))
            })
        })
        .at(#path)
    }
}

/// The client method of the operation: it sends the parameters as one tuple.
fn client_method(sig: &Signature, types: &OpTypes<'_>, cx: &SpecContext) -> ClientMethod {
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
