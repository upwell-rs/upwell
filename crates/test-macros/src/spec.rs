//! The test protocol's side of `#[test_spec]`.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::ext::IdentExt as _;
use syn::parse::ParseStream;
use syn::{
    Expr, FnArg, Ident, ItemTrait, LitStr, Meta, PatType, Signature, Token, TraitItemFn, Type,
    parse_quote,
};
use upwell_macros_core::attr::{output_type, result_type_args};
use upwell_macros_core::client::{ClientMethod, spec_client_impl};
use upwell_macros_core::extend::ParseKeyed;
use upwell_macros_core::paths::Paths;
use upwell_macros_core::spec::{
    OpTypes, ParseSpecMethod, SpecContext, SpecOp, SpecProtocol, bridge_ident, call_context_ident,
};

use crate::client;
use crate::markers::{AUDITED, MARKERS, Markers, take_marker};

/// The name of the test protocol.
pub const PROTOCOL: &str = "test";

/// [`PROTOCOL`] as the literal a macro hands to the seam.
pub fn protocol_name() -> LitStr {
    LitStr::new(PROTOCOL, Span::call_site())
}

/// The spec argument that names the service in the paths clients call.
const SERVICE: &str = "service";

/// The spec argument that names another protocol than the test protocol.
const FOREIGN: &str = "protocol";

/// The test protocol's spec extension. A method marked `#[op]` is an operation, a unary one without
/// a `#[shape(..)]`. The attributes below mark one too, with or without `#[op]`.
///
/// The bridge of an `#[audited]` operation records the call in the call context and then calls
/// the operation; with `#[audited(expr)]` it answers with `expr` instead.
///
/// `#[shape(..)]` on an operation, with a variant of [`SpecShape`], describes it with another
/// shape, and its client method calls the capability of that shape. It is still routed as a unary
/// operation. `#[shape(<shape>, client = <shape>)]` gives the client method a shape of its own, so
/// that the two can disagree.
///
/// A `#[server_only]` operation has no client method. A `#[tagged]` one has a second method
/// `<operation>_with_tag`, which takes a tag after the request and adds it to the path as `#<tag>`.
///
/// Clients call an operation at `<service>.<operation>`, where the service is the argument
/// `service = ".."` or the trait's name.
///
/// `protocol = ".."` gives the spec the name of another protocol, whose lowering is otherwise the
/// same, so that an implementation differs from it in the name alone.
#[derive(Default)]
pub struct TestSpec {
    service: Option<LitStr>,
    protocol: Option<LitStr>,
    /// The operations whose client method has a tagged sibling.
    tagged: Vec<Ident>,
}

impl ToTokens for TestSpec {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for TestSpec {
    fn parse_keyed(&mut self, key: &Ident, input: ParseStream) -> syn::Result<bool> {
        let argument = if key == SERVICE {
            &mut self.service
        } else if key == FOREIGN {
            &mut self.protocol
        } else {
            return Ok(false);
        };

        input.parse::<Token![=]>()?;

        if argument.replace(input.parse()?).is_some() {
            return Err(syn::Error::new(
                key.span(),
                format!("duplicate `{key}` argument"),
            ));
        }

        Ok(true)
    }

    fn expected_keys() -> &'static [&'static str] {
        &[SERVICE, FOREIGN]
    }
}

impl ParseSpecMethod for TestSpec {
    fn spec_context(&mut self, _item: &ItemTrait, paths: &Paths) -> syn::Result<SpecProtocol> {
        let call = paths.plugin("TestSpecCall");
        let routes = paths.plugin("TestRoutes");
        let name = self.protocol.take().unwrap_or_else(protocol_name);

        Ok(SpecProtocol::new(
            name,
            parse_quote!(#call),
            (parse_quote!(ROUTES), parse_quote!(#routes<Self>)),
        )
        .with_markers(&MARKERS))
    }

    fn parse_spec_method(
        &mut self,
        method: &mut TraitItemFn,
        cx: &SpecContext,
    ) -> syn::Result<SpecOp> {
        let markers = Markers::take(method)?;
        let dispatch = take_dispatch(method, cx)?;
        let ident = &method.sig.ident;
        let carried = Carried::of(&method.sig);
        let input = carried.input();
        let path = self.path(ident, cx);
        let op = SpecOp::new(markers.shape, carried.op_types())
            .with_op_impls(marker_impl(&path, ident, cx)?)
            .with_dispatch(dispatch.unwrap_or_default())
            .with_route(route(&method.sig, &carried, &path, cx));
        let Some(call) = markers.client else {
            return Ok(op);
        };

        if call.tagged {
            self.tagged.push(ident.clone());
        }

        Ok(op.with_client(client::method(
            ident,
            path,
            call.capability,
            input,
            carried.output,
            &carried.error,
        )))
    }

    fn extra_client_tokens(
        &self,
        cx: &SpecContext,
        client_ident: &Ident,
        methods: &[ClientMethod],
    ) -> TokenStream {
        let siblings: Vec<_> = methods
            .iter()
            .filter(|method| self.tagged.contains(&method.ident))
            .map(client::tagged)
            .collect();

        spec_client_impl(client_ident, &siblings, cx.generics(), &cx.paths).unwrap_or_default()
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

/// The impl on the marker of the operation `op` called at `path`. Its tokens use the prelude by bare
/// name, as those of a protocol may.
fn marker_impl(path: &str, op: &Ident, cx: &SpecContext) -> syn::Result<TokenStream> {
    let marker = cx.marker_ty(op)?;
    let (impl_generics, _, where_clause) = cx.generics().split_for_impl();

    Ok(quote! {
        #[allow(dead_code)]
        impl #impl_generics #marker #where_clause {
            pub const PATH: &'static str = #path;

            /// The path, as a lookup of a `Key` that can be sent gives it.
            pub fn path_for<Key: Send>(_: &Key) -> Option<Result<&'static str, String>> {
                Some(Ok(#path))
            }
        }
    })
}

/// Strips the `#[audited]` attribute of `method` and returns the dispatch it stands for.
fn take_dispatch(method: &mut TraitItemFn, cx: &SpecContext) -> syn::Result<Option<TokenStream>> {
    let Some(attr) = take_marker(method, AUDITED)? else {
        return Ok(None);
    };
    let call = call_context_ident();
    let spec_path = cx.trait_path();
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

            <Self as #spec_path>::#ident(self #(, #params)*).await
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
    let spec_path = cx.trait_path();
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
    let call = quote!(<Self as #spec_path>::#bridge(spec, cx #(, #args)*).await);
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
