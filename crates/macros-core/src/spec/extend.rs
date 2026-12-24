//! The protocol author's seam: what a protocol hands the spec expansion, and what it gets back.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, ItemTrait, LitStr, TraitItemFn};

use crate::client::{Capability, ClientMethod};
use crate::extend::NoExt;
use crate::paths::Paths;

#[cfg(test)]
pub(super) mod tests;

/// What the framework knows about the spec trait while its methods are parsed. Build it with
/// [`SpecContext::new`].
#[non_exhaustive]
pub struct SpecContext {
    /// The spec trait's name.
    pub trait_ident: Ident,
    /// The resolved crate roots.
    pub paths: Paths,
    /// The protocol-wide facts, from [`ParseSpecMethod::spec_context`].
    pub protocol: SpecProtocol,
    /// The codec the spec uses by default, from
    /// [`SpecArgs::default_codec`](super::SpecArgs::default_codec).
    pub default_codec: Option<syn::Path>,
    /// The trait's `#[doc]` attributes.
    pub docs: Vec<syn::Attribute>,
}

impl SpecContext {
    /// Describes the spec trait `trait_ident` of the protocol `protocol`. The spec expansion
    /// calls this, and so does a protocol crate that tests its
    /// [`ParseSpecMethod::parse_spec_method`].
    ///
    /// There is no default codec and there are no `#[doc]` attributes.
    #[must_use]
    pub fn new(trait_ident: Ident, paths: Paths, protocol: SpecProtocol) -> Self {
        Self {
            trait_ident,
            paths,
            protocol,
            default_codec: None,
            docs: Vec::new(),
        }
    }

    /// Sets the codec the spec uses by default.
    #[must_use]
    pub fn with_default_codec(mut self, default_codec: syn::Path) -> Self {
        self.default_codec = Some(default_codec);
        self
    }

    /// Sets the trait's `#[doc]` attributes.
    #[must_use]
    pub fn with_docs(mut self, docs: Vec<syn::Attribute>) -> Self {
        self.docs = docs;
        self
    }
}

/// A protocol's description of one operation it claims. Build it with [`SpecOp::new`].
#[non_exhaustive]
pub struct SpecOp {
    /// The client method that calls the operation. The spec expansion adds the operation's docs
    /// and `#[cfg]` attributes to it, and it cannot be named `new`, `transport` or as the accessor
    /// of an extended spec's client. An [`override_body`](ClientMethod::override_body) reaches the
    /// transport with `self.transport()`, a `&C`, since the client may borrow it.
    pub client: ClientMethod,
    /// The operation's call shape.
    pub shape: SpecShape,
    /// The request type.
    pub input: TokenStream,
    /// The response type.
    pub output: TokenStream,
    /// The error type.
    pub error: TokenStream,
    /// The body of the operation's hidden `__upwell_call_<op>` bridge.
    pub dispatch: TokenStream,
    /// The operation's element of the registration constant.
    pub route: TokenStream,
    /// Extra impls on the operation's marker type.
    pub op_impls: TokenStream,
}

impl SpecOp {
    /// Describes the operation that `client` calls with the call shape `shape`. A protocol crate
    /// calls this from [`ParseSpecMethod::parse_spec_method`] and then the setters.
    ///
    /// The request and response types are `()` and the error type is
    /// `::core::convert::Infallible`. The dispatch body, the route and the marker impls are
    /// empty.
    #[must_use]
    pub fn new(client: ClientMethod, shape: SpecShape) -> Self {
        Self {
            client,
            shape,
            input: quote!(()),
            output: quote!(()),
            error: quote!(::core::convert::Infallible),
            dispatch: TokenStream::new(),
            route: TokenStream::new(),
            op_impls: TokenStream::new(),
        }
    }

    /// Sets the request type.
    ///
    /// The type becomes `Operation::Input` of the operation's marker, outside the trait. So it
    /// cannot borrow (no reference without a lifetime, no `'_` and no lifetime but `'static`),
    /// and it must be at least as visible as the trait.
    #[must_use]
    pub fn with_input(mut self, input: TokenStream) -> Self {
        self.input = input;
        self
    }

    /// Sets the response type.
    ///
    /// The type becomes `Operation::Output` of the operation's marker, outside the trait. So it
    /// cannot borrow (no reference without a lifetime, no `'_` and no lifetime but `'static`),
    /// and it must be at least as visible as the trait.
    #[must_use]
    pub fn with_output(mut self, output: TokenStream) -> Self {
        self.output = output;
        self
    }

    /// Sets the error type.
    ///
    /// The type becomes `Operation::Error` of the operation's marker, outside the trait. So it
    /// cannot borrow (no reference without a lifetime, no `'_` and no lifetime but `'static`),
    /// and it must be at least as visible as the trait.
    #[must_use]
    pub fn with_error(mut self, error: TokenStream) -> Self {
        self.error = error;
        self
    }

    /// Sets the body of the operation's hidden `__upwell_call_<op>` bridge.
    ///
    /// It runs as the body of an async function whose variables are `self`, the call context `cx`
    /// (a `&mut` to [`SpecProtocol::call_context`]) and the operation's own parameters, and it
    /// yields the operation's return value. Name the parameters with the identifiers of the
    /// method's signature, and `self` and `cx` with the call-site span that `quote!` gives them.
    /// Without a dispatch, the bridge calls the operation.
    ///
    /// An implementation that overrides the bridge replaces the whole of it, so this body does not
    /// run there. Every method with context parameters does: its generated bridge resolves them and
    /// calls the implementation, nothing else. So what each call needs, such as reading the
    /// parameters from the request and writing the answer, belongs in the
    /// [route](Self::with_route), which runs whether or not the bridge is overridden.
    #[must_use]
    pub fn with_dispatch(mut self, dispatch: TokenStream) -> Self {
        self.dispatch = dispatch;
        self
    }

    /// Sets the operation's element of the registration constant, a const expression inside the
    /// trait, where `Self` is the implementation. An operation without one is not registered.
    ///
    /// Call the bridge through the trait from [`SpecContext::trait_ident`], as
    /// `<Self as Spec>::..`, since an extended spec may have an operation of the same name.
    /// [`bridge_ident`](super::bridge_ident) gives the bridge's name.
    #[must_use]
    pub fn with_route(mut self, route: TokenStream) -> Self {
        self.route = route;
        self
    }

    /// Sets the extra impls on the operation's marker type.
    ///
    /// They are items of a `const _` block beside the trait, where the marker is in scope under
    /// the name [`marker_ident`](super::marker_ident) gives. Paths and types resolve there as
    /// the trait writes them, except that the marker shadows a type of the same name, so name
    /// the operation's types as the marker's `Operation` types.
    #[must_use]
    pub fn with_op_impls(mut self, op_impls: TokenStream) -> Self {
        self.op_impls = op_impls;
        self
    }
}

/// The call shape of an operation, as the macro sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpecShape {
    /// One request, one response.
    Unary,
    /// One request, a stream of responses.
    ServerStreaming,
    /// A stream of requests, one response.
    ClientStreaming,
    /// A stream of requests and a stream of responses.
    Bidi,
    /// A message a protocol defines outside the four call shapes above.
    Message,
}

impl From<Capability> for SpecShape {
    fn from(capability: Capability) -> Self {
        match capability {
            Capability::Unary => Self::Unary,
            Capability::ServerStreaming => Self::ServerStreaming,
            Capability::ClientStreaming => Self::ClientStreaming,
            Capability::BidiStreaming => Self::Bidi,
        }
    }
}

/// A protocol's lowering of a spec trait, the spec-side analogue of
/// [`ParseMethod`](crate::ParseMethod).
pub trait ParseSpecMethod: Default {
    /// Describes the protocol for the trait `item`. Asked before any method is parsed.
    fn spec_context(&self, item: &ItemTrait, paths: &Paths) -> syn::Result<SpecProtocol>;

    /// Inspects one trait method, stripping the protocol's marker attributes.
    ///
    /// `Some(..)` claims the method as an operation; `None` leaves it unchanged.
    fn parse_spec_method(
        &mut self,
        method: &mut TraitItemFn,
        cx: &SpecContext,
    ) -> syn::Result<Option<SpecOp>>;

    /// Extra items the protocol emits beside the spec trait, alongside the generated client
    /// `client_ident`. Empty by default.
    ///
    /// Unlike those of
    /// [`ParseMethod::extra_client_tokens`](crate::ParseMethod::extra_client_tokens), the items
    /// are compiled only with the `client` feature of the spec crate; any other gating is the
    /// protocol's. The [`attrs`](ClientMethod::attrs) of `methods` hold the operations' docs and
    /// `#[cfg]` attributes, which an item for one method repeats.
    ///
    /// The client is `Client<C, __UpwellHolder = C>` and holds its transport `C` through
    /// `__UpwellHolder`. Items of
    /// `impl<C, __UpwellHolder: ::core::borrow::Borrow<C>> Client<C, __UpwellHolder>` that reach
    /// the transport with `self.transport()` are also on the client an extending spec's accessor
    /// gives; those of `impl<C> Client<C>` are only on a client that owns its transport. Keep the
    /// parameter's name: a plain one such as `H` hides an operation's type of that name.
    ///
    /// `Client::__upwell_over(holder)` builds a client over any `Borrow<C>`. One that holds its
    /// transport neither as `C` nor as `&C`, such as through an `Arc<C>`, has the operations but
    /// not the accessors of the extended specs' clients, since one signature cannot return the
    /// borrow of every holder. `Client::<C, &C>::__upwell_over(client.transport())` has them.
    fn extra_client_tokens(
        &self,
        client_ident: &Ident,
        methods: &[ClientMethod],
        paths: &Paths,
    ) -> TokenStream {
        let _ = (client_ident, methods, paths);

        TokenStream::new()
    }
}

/// The protocol-wide facts a [`ParseSpecMethod`] supplies for a spec. Build it with
/// [`SpecProtocol::new`].
#[non_exhaustive]
pub struct SpecProtocol {
    /// The protocol's name.
    pub name: LitStr,
    /// The type of the context an operation is called with on the server.
    pub call_context: syn::Type,
    /// The type of the registration constant: a `&'static` slice of the operations' routes.
    pub registration_ty: syn::Type,
    /// The `<REGISTRATION>` part of the `__UPWELL_<REGISTRATION>` constant, such as `ROUTES`.
    pub registration_ident: Ident,
}

impl SpecProtocol {
    /// Describes the protocol `name`, whose operations are called on the server with a
    /// `call_context`. A protocol crate calls this from [`ParseSpecMethod::spec_context`].
    ///
    /// `registration` is the `<REGISTRATION>` name part of the registration constant and the
    /// constant's type. A protocol that has a trait for its operation markers implements it
    /// through [`SpecOp::with_op_impls`].
    #[must_use]
    pub fn new(name: LitStr, call_context: syn::Type, registration: (Ident, syn::Type)) -> Self {
        let (registration_ident, registration_ty) = registration;

        Self {
            name,
            call_context,
            registration_ty,
            registration_ident,
        }
    }
}

impl ParseSpecMethod for NoExt {
    fn spec_context(&self, item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
        Err(syn::Error::new(
            item.ident.span(),
            "`#[spec]` needs a protocol",
        ))
    }

    fn parse_spec_method(
        &mut self,
        _method: &mut TraitItemFn,
        _cx: &SpecContext,
    ) -> syn::Result<Option<SpecOp>> {
        Ok(None)
    }
}
