//! The test protocol's side of `#[test_spec]`.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::ext::IdentExt as _;
use syn::parse::ParseStream;
use syn::{
    Attribute, Expr, FnArg, Ident, ItemTrait, LitStr, Meta, PatType, Path, Signature, Token,
    TraitItemFn, Type, parse_quote,
};
use upwell_macros_core::attr::{output_type, result_type_args};
use upwell_macros_core::client::{Capability, ClientMethod};
use upwell_macros_core::extend::ParseKeyed;
use upwell_macros_core::paths::Paths;
use upwell_macros_core::spec::{
    OpTypes, ParseSpecMethod, SpecContext, SpecOp, SpecProtocol, SpecShape, bridge_ident,
    call_context_ident,
};

/// The attribute that gives an operation a dispatch.
const AUDITED: &str = "audited";

/// The attribute of an operation that no client calls.
const SERVER_ONLY: &str = "server_only";

/// The spec argument that names the service in the paths clients call.
const SERVICE: &str = "service";

/// The test protocol's spec extension: it claims every `async fn` as a unary operation.
///
/// The bridge of an `#[audited]` operation records the call in the call context and then calls
/// the operation; with `#[audited(expr)]` it answers with `expr` instead.
///
/// `#[shape(..)]` on an operation, with a variant of [`SpecShape`], describes it with another
/// shape. It is still routed and called as a unary operation.
///
/// A `#[server_only]` operation has no client method.
///
/// Clients call an operation at `<service>.<operation>`, where the service is the argument
/// `service = ".."` or the trait's name.
#[derive(Default)]
pub struct TestSpec {
    service: Option<LitStr>,
}

impl ToTokens for TestSpec {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for TestSpec {
    fn parse_keyed(&mut self, key: &Ident, input: ParseStream) -> syn::Result<bool> {
        if key != SERVICE {
            return Ok(false);
        }

        input.parse::<Token![=]>()?;

        if self.service.replace(input.parse()?).is_some() {
            return Err(syn::Error::new(key.span(), "duplicate `service` argument"));
        }

        Ok(true)
    }

    fn expected_keys() -> &'static [&'static str] {
        &[SERVICE]
    }
}

impl ParseSpecMethod for TestSpec {
    fn spec_context(&mut self, _item: &ItemTrait, paths: &Paths) -> syn::Result<SpecProtocol> {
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
        let server_only = take_server_only(method)?;
        let dispatch = take_dispatch(method, cx)?;
        let carried = Carried::of(&method.sig);
        let path = self.path(&method.sig.ident, cx);
        let op = SpecOp::new(shape, carried.op_types())
            .with_op_impls(marker_impl(&path, &cx.marker_path(&method.sig.ident)?))
            .with_dispatch(dispatch.unwrap_or_default())
            .with_route(route(&method.sig, &carried, &path, cx));

        if server_only {
            return Ok(Some(op));
        }

        Ok(Some(op.with_client(client_method(
            &method.sig,
            &carried,
            path,
        ))))
    }
}

impl TestSpec {
    /// The path clients call the operation `op` at.
    fn path(&self, op: &Ident, cx: &SpecContext) -> String {
        let service = self
            .service
            .as_ref()
            .map_or_else(|| cx.trait_ident.to_string(), LitStr::value);

        format!("{service}.{}", op.unraw())
    }
}

/// The impl on the marker of the operation called at `path`. Its tokens use the prelude by bare
/// name, as those of a protocol may.
fn marker_impl(path: &str, marker: &Path) -> TokenStream {
    quote! {
        #[allow(dead_code)]
        impl #marker {
            pub const PATH: &'static str = #path;

            /// The path, as a lookup of a `T` that can be sent gives it.
            pub fn path_for<T: Send>(_: &T) -> Option<Result<&'static str, String>> {
                Some(Ok(#path))
            }
        }
    }
}

/// Strips the first attribute `name` of `method` and returns it.
fn take_attribute(method: &mut TraitItemFn, name: &str) -> Option<Attribute> {
    let index = method
        .attrs
        .iter()
        .position(|attr| attr.path().is_ident(name))?;

    Some(method.attrs.remove(index))
}

/// Strips `#[server_only]` from `method`, and says whether there was one. It takes no argument
/// and is written once.
fn take_server_only(method: &mut TraitItemFn) -> syn::Result<bool> {
    let Some(attr) = take_attribute(method, SERVER_ONLY) else {
        return Ok(false);
    };

    attr.meta.require_path_only()?;

    if let Some(repeat) = take_attribute(method, SERVER_ONLY) {
        return Err(syn::Error::new_spanned(
            repeat,
            "duplicate `#[server_only]` attribute",
        ));
    }

    Ok(true)
}

/// Strips the `#[audited]` attribute of `method` and returns the dispatch it stands for.
fn take_dispatch(method: &mut TraitItemFn, cx: &SpecContext) -> syn::Result<Option<TokenStream>> {
    let Some(attr) = take_attribute(method, AUDITED) else {
        return Ok(None);
    };
    let call = call_context_ident();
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
            #call.audit(::std::format!("{}{:?}", #name, (#(&#params,)*))).await;

            <Self as #trait_ident>::#ident(self #(, #params)*).await
        }));
    };

    Ok(Some(quote! {
        #call.audit(::std::string::String::from(#name)).await;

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
    let Some(attr) = take_attribute(method, "shape") else {
        return Ok(SpecShape::Unary);
    };
    let shape: Ident = attr.parse_args()?;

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
struct Carried<'a> {
    params: Vec<&'a Type>,
    output: Type,
    error: Type,
    fallible: bool,
}

impl<'a> Carried<'a> {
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

    /// The types as the marker of the operation has them, with the parameters as one tuple.
    fn op_types(&self) -> OpTypes {
        OpTypes::new(self.input(), self.output.clone(), self.error.clone())
    }

    /// The tuple of the parameter types, which a client sends.
    fn input(&self) -> Type {
        let params = &self.params;

        parse_quote!((#(#params,)*))
    }
}

/// The operation's route: it takes the parameters out of the message, calls the bridge and
/// answers with a `Result`, also for an operation that cannot fail. Clients call it at `path`.
fn route(sig: &Signature, carried: &Carried<'_>, path: &str, cx: &SpecContext) -> TokenStream {
    let op_route = cx.paths.plugin("TestOpRoute");
    let message = cx.paths.plugin("TestMessage");
    let trait_ident = &cx.trait_ident;
    let name = sig.ident.unraw().to_string();
    let bridge = bridge_ident(&sig.ident);
    let Carried {
        params,
        output,
        error,
        fallible,
    } = carried;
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

/// The client method of the operation called at `path`: it sends the parameters as one tuple.
fn client_method(sig: &Signature, carried: &Carried<'_>, path: String) -> ClientMethod {
    let error = &carried.error;

    ClientMethod::new(
        sig.ident.clone(),
        path,
        Capability::Unary,
        carried.output.clone(),
    )
    .with_request(carried.input())
    .with_error_ty(quote!(#error))
}
