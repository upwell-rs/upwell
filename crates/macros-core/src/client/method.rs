//! The hint a protocol gives for one client method, and the method's assembly from it.

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Ident, Type};

use crate::paths::Paths;

use super::form::{transport_ident, transport_param};

/// Which client capability a method needs. It selects the call the method makes on the transport
/// `C` and the `where C: ..` bound the method carries, so calling the method over a transport
/// without that call shape is a bound error at the call site.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    Unary,
    ServerStreaming,
    ClientStreaming,
    BidiStreaming,
}

/// A protocol's description ("hint") of one client method. The protocol fills it from its own
/// signature analysis (which extractors mean a request body, a stream, an error type); the
/// framework assembles the call signature, body and capability bound and emits the client.
///
/// Build it with [`ClientMethod::new`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ClientMethod {
    /// The generated method name.
    pub ident: Ident,
    /// The wire path the client calls (e.g. `"Service.method"`).
    pub path: String,
    /// The call shape.
    pub capability: Capability,
    /// The unary/server-streaming request value type the method *takes*, or `None` for a
    /// no-body call. For HTTP this is the raw `T` (e.g. `SumIn`), the ergonomic surface; the
    /// wire body type it is encoded as may differ — see [`encode_as`](Self::encode_as).
    pub request: Option<Type>,
    /// Overrides the wire body type (`Encodes<B>` and the request envelope's `B`) when it
    /// differs from the [`request`](Self::request) param type. `None` encodes the param type
    /// as-is (RPC). HTTP sets it to the `HttpBody` wrapper (`Json<T>`/`Form<T>`) while the
    /// param stays the raw `T`, and the `request_builder` wraps it.
    pub encode_as: Option<TokenStream>,
    /// The client/bidi-streaming request *item* type (`None` for non-streaming-input).
    pub req_item: Option<Type>,
    /// The server/bidi-streaming response *item* type (`None` for non-streaming-output).
    pub resp_item: Option<Type>,
    /// The unary/client-streaming success type.
    pub response: Type,
    /// The decoded error body type (protocol-specific — RPC uses `<E as ResponseError>::Body`).
    /// `None` leaves the framework default `::upwell::client::Raw` (an opaque error body).
    pub error_ty: Option<TokenStream>,
    /// Extra leading method parameters before the request body (HTTP path/query params).
    /// Empty for RPC. Spliced into the signature and visible to [`request_builder`](Self::request_builder).
    pub extra_args: Vec<(Ident, TokenStream)>,
    /// The request envelope type pinned by the `Unary<Request<B> = ..>` bound. `None` means the
    /// body passes through unchanged (`Request<B> = B`, RPC); `Some(ty)` pins a richer envelope
    /// (HTTP's `http::Request<B>`), so the generated method may construct it.
    pub request_envelope: Option<TokenStream>,
    /// Builds the request envelope value passed to the capability call. `None` forwards the body
    /// argument as-is (passthrough); `Some(expr)` builds it (HTTP constructs the `http::Request`).
    /// The expression can name the transport with [`transport_ident`](super::transport_ident).
    pub request_builder: Option<TokenStream>,
    /// The response envelope type pinned by the `Unary<Response<R> = ..>` bound, and the method's
    /// success return type. `None` returns the decoded body unchanged (`Response<R> = R`, RPC);
    /// `Some(ty)` returns a richer envelope (HTTP's `HttpResponse<R>`, which derefs to `R`).
    pub response_envelope: Option<TokenStream>,
    /// Maps the call result before returning. `None` returns it unchanged; `Some(expr)` is applied
    /// as `.map(#expr)` — for a protocol whose response needs a post-step the codec can't express.
    pub response_mapper: Option<TokenStream>,

    /// **Override** — replaces the whole where-clause for this method when the standard capability
    /// bound does not fit. It names the transport's type with
    /// [`transport_param`](super::transport_param), written `C` below. HTTP server-streaming sets
    /// `C: HttpStreaming + Encodes<B>`, since it calls an HTTP-specific capability rather than the
    /// agnostic one. `None` uses the capability default (`C: <Cap> + Encodes<..> + Decodes<..>`).
    pub override_bounds: Option<TokenStream>,
    /// **Override** — replaces the method's return type. `None` uses the capability default.
    pub override_ret: Option<TokenStream>,
    /// **Override** — replaces the method body. `None` uses the capability default,
    /// [`default_call`](Self::default_call) at [`path`](Self::path). The framework still assembles the signature; only the body
    /// is the protocol's, for a call the standard capability cannot express (e.g. byte stream +
    /// decode).
    ///
    /// The body reaches the transport, a `&C`, with the variable
    /// [`transport_ident`](super::transport_ident), which the framework binds before it. It then
    /// works in both [forms](super::ClientForm) of a client.
    pub override_body: Option<TokenStream>,

    /// Extra parameters appended **after** the body (mirroring [`extra_args`](Self::extra_args),
    /// which lead). Each `(name, type)` becomes a `, name: type` in the signature and is in scope for
    /// the method body / `request_builder`, for every call shape. A streamed request is the body
    /// they follow. Empty for most methods; a protocol uses it for an extra trailing input a variant
    /// method carries (e.g. the axum HTTP `_with_headers` variant).
    pub trailing_args: Vec<(Ident, TokenStream)>,

    /// Attributes emitted on the generated `pub async fn` (e.g. `#[inline(always)]` on a thin
    /// forwarding method). Empty for most methods.
    pub attrs: Vec<TokenStream>,
}

/// The parts of a generated client method that its hint decides.
pub(super) struct MethodParts {
    /// The parameters, `&self` included.
    pub(super) args: TokenStream,
    /// The return type.
    pub(super) ret: TokenStream,
    /// The body.
    pub(super) body: TokenStream,
    /// The full `C: ..` predicate the transport must meet, so that one `impl` block can host
    /// methods of every capability.
    pub(super) bounds: TokenStream,
}

/// How a call with one request message carries it. Without a request type it sends the unit body,
/// so the protocol must encode `()`.
struct RequestParts {
    /// The method's parameter with its leading comma, or nothing.
    param: TokenStream,
    /// The value the capability call gets.
    value: TokenStream,
    /// The wire body type, which [`ClientMethod::encode_as`] may set apart from the parameter's.
    body_ty: TokenStream,
}

impl ClientMethod {
    /// The default body of this method with the call made at `path`: the call of its capability on
    /// the variable [`transport_ident`], awaited, with the request as the method takes it.
    ///
    /// A protocol writes the [`override_body`](Self::override_body) of a sibling method with it,
    /// such as one that calls another path and takes [`trailing_args`](Self::trailing_args).
    #[must_use]
    pub fn default_call(&self, path: &impl ToTokens) -> TokenStream {
        let transport = transport_ident();

        match self.capability {
            Capability::Unary => {
                let value = self.request_parts().value;
                let call = self.request_builder.as_ref().unwrap_or(&value);
                let map = self
                    .response_mapper
                    .as_ref()
                    .map(|mapper| quote!(.map(#mapper)));

                quote!(#transport.unary(#path, #call).await #map)
            }

            Capability::ServerStreaming => {
                let value = self.request_parts().value;

                quote!(#transport.server_stream(#path, #value).await)
            }

            Capability::ClientStreaming => quote!(#transport.client_stream(#path, input).await),
            Capability::BidiStreaming => quote!(#transport.bidi_stream(#path, input).await),
        }
    }

    /// Assembles this method's parts from its hint, with a default body that calls the capability
    /// on the variable [`transport_ident`]. The override hints
    /// ([`override_ret`](Self::override_ret) / `override_body` / `override_bounds`) replace the
    /// capability-derived pieces when a method's call cannot be expressed by the standard
    /// capability (e.g. HTTP server-streaming, which calls an HTTP-specific capability and decodes
    /// the body stream).
    ///
    /// The status in every `ClientError<S, E>` is a projection off the transport `C`, since every
    /// capability requires `C: Transport`. The client so surfaces RPC's packed status or HTTP's
    /// `http::StatusCode` without naming either.
    pub(super) fn build(&self, paths: &Paths) -> MethodParts {
        let c = transport_param();
        let client_error = paths.client("ClientError");
        let transport = paths.client("Transport");
        let stream_arg = paths.client("StreamArg");
        let server_streaming = paths.client("ServerStreaming");
        let client_streaming = paths.client("ClientStreaming");
        let bidi_streaming = paths.client("BidiStreaming");
        let unary = paths.client("Unary");
        let encodes = paths.client("Encodes");
        let decodes = paths.client("Decodes");
        let raw = paths.client("Raw");
        let response = &self.response;
        let resp_item = self.resp_item.as_ref().unwrap_or(response);
        let req_item = or_unit(self.req_item.as_ref());
        let err = self.error_ty.clone().unwrap_or_else(|| quote!(#raw));
        let status = quote!(<#c as #transport>::Status);
        let extra_params = params(&self.extra_args);
        let trailing_params = params(&self.trailing_args);
        let RequestParts { param, body_ty, .. } = self.request_parts();
        let stream_args = quote! {
            &self #extra_params,
            input: impl ::core::convert::Into<#stream_arg<#req_item>> + ::core::marker::Send
            #trailing_params
        };

        let (args, ret, bounds) = match self.capability {
            Capability::Unary => {
                let req_env = self.request_envelope.as_ref().unwrap_or(&body_ty);
                let resp_env = self
                    .response_envelope
                    .clone()
                    .unwrap_or_else(|| quote!(#response));

                (
                    quote!(&self #extra_params #param #trailing_params),
                    quote!(::core::result::Result<#resp_env, #client_error<#status, #err>>),
                    quote! {
                        #c: #unary<Request<#body_ty> = #req_env, Response<#response> = #resp_env>
                            + #encodes<#body_ty>
                            + #decodes<#response>
                    },
                )
            }

            Capability::ServerStreaming => (
                quote!(&self #extra_params #param #trailing_params),
                quote! {
                    ::core::result::Result<
                        <#c as #server_streaming>::Responses<#resp_item, #err>,
                        #client_error<#status, #err>,
                    >
                },
                quote!(#c: #server_streaming + #encodes<#body_ty> + #decodes<#resp_item>),
            ),

            Capability::ClientStreaming => (
                stream_args,
                quote!(::core::result::Result<#response, #client_error<#status, #err>>),
                quote!(#c: #client_streaming + #encodes<#req_item> + #decodes<#response>),
            ),

            Capability::BidiStreaming => (
                stream_args,
                quote! {
                    ::core::result::Result<
                        <#c as #bidi_streaming>::Responses<#resp_item, #err>,
                        #client_error<#status, #err>,
                    >
                },
                quote!(#c: #bidi_streaming + #encodes<#req_item> + #decodes<#resp_item>),
            ),
        };

        MethodParts {
            args,
            ret: self.override_ret.clone().unwrap_or(ret),
            body: self
                .override_body
                .clone()
                .unwrap_or_else(|| self.default_call(&self.path)),
            bounds: self.override_bounds.clone().unwrap_or(bounds),
        }
    }

    /// How a unary or server-streaming call takes, forwards and encodes its request.
    fn request_parts(&self) -> RequestParts {
        let request = self.request.as_ref();
        let encode_as = self.encode_as.clone();

        RequestParts {
            param: request.map_or_else(TokenStream::new, |ty| quote!(, request: #ty)),
            value: request.map_or_else(|| quote!(()), |_| quote!(request)),
            body_ty: encode_as.unwrap_or_else(|| or_unit(request)),
        }
    }
}

/// The type `ty`, or `()` without one.
fn or_unit(ty: Option<&Type>) -> TokenStream {
    ty.map_or_else(|| quote!(()), |ty| quote!(#ty))
}

/// The parameters `args` as a signature continues with them, each after a comma.
fn params(args: &[(Ident, TokenStream)]) -> TokenStream {
    let params = args.iter().map(|(name, ty)| quote!(, #name: #ty));

    quote!(#(#params)*)
}
