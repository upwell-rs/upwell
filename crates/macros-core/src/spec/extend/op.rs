//! A protocol's description of one operation.

use proc_macro2::TokenStream;
use syn::{Ident, Type};

use crate::client::{Capability, ClientMethod};

/// The types an operation carries. Build them with [`OpTypes::new`].
///
/// Each becomes an associated type of the `Operation` impl of the operation's marker, outside the
/// trait. So it cannot borrow (no reference without a lifetime, no `'_` and no lifetime but
/// `'static`), and it must be at least as visible as the trait.
#[derive(Clone)]
#[non_exhaustive]
pub struct OpTypes {
    /// The request type, `Operation::Input`.
    pub input: Type,
    /// The response type, `Operation::Output`.
    pub output: Type,
    /// The error type, `Operation::Error`.
    pub error: Type,
}

impl OpTypes {
    /// The types of an operation that takes `input` and gives `output` or fails with `error`. An
    /// operation that takes nothing has the input `()`, and one that cannot fail has the error
    /// `::core::convert::Infallible`.
    #[must_use]
    pub fn new(input: Type, output: Type, error: Type) -> Self {
        Self {
            input,
            output,
            error,
        }
    }
}

/// A protocol's description of one operation. Build it with [`SpecOp::new`].
#[non_exhaustive]
pub struct SpecOp {
    /// The client method that calls the operation, or `None` for an operation no client calls.
    /// See [`with_client`](Self::with_client).
    pub client: Option<ClientMethod>,
    /// The operation's call shape.
    pub shape: SpecShape,
    /// The types the operation carries.
    pub types: OpTypes,
    /// The body of the operation's hidden `__upwell_call_<op>` bridge.
    pub dispatch: TokenStream,
    /// The operation's element of the registration constant.
    pub route: TokenStream,
    /// Extra impls on the operation's marker type.
    pub op_impls: TokenStream,
}

impl SpecOp {
    /// Describes an operation with the call shape `shape` that carries `types`. A protocol crate
    /// calls this from
    /// [`ParseSpecMethod::parse_spec_method`](super::ParseSpecMethod::parse_spec_method)
    /// and then the setters.
    ///
    /// There is no client method, and the dispatch body, the route and the marker impls are empty.
    #[must_use]
    pub fn new(shape: SpecShape, types: OpTypes) -> Self {
        Self {
            client: None,
            shape,
            types,
            dispatch: TokenStream::new(),
            route: TokenStream::new(),
            op_impls: TokenStream::new(),
        }
    }

    /// Sets the client method that calls the operation.
    ///
    /// The spec expansion adds the operation's docs, `#[cfg]` and `#[deprecated]` attributes to
    /// it, and it cannot be named `new` or as the accessor of an extended spec's client. Its
    /// [`capability`](ClientMethod::capability) is that of the operation's shape, unless that is
    /// [`SpecShape::Message`]. An [`override_body`](ClientMethod::override_body) reaches the
    /// transport with the variable [`transport_ident`](crate::client::transport_ident).
    ///
    /// Without one, the spec's client has no method for the operation and its marker has no
    /// `CallableWith` impl. The marker, the bridge, the route and the descriptor's entry are there
    /// all the same.
    #[must_use]
    pub fn with_client(mut self, client: ClientMethod) -> Self {
        self.client = Some(client);
        self
    }

    /// Sets the body of the operation's hidden `__upwell_call_<op>` bridge.
    ///
    /// It runs as the body of an async function whose variables are `self`, the call context (a
    /// `&mut` to [`SpecProtocol::call_context`](super::SpecProtocol::call_context)) and the
    /// operation's own parameters, and it yields the operation's return value. Name the parameters
    /// with the identifiers of the method's signature, the call context with
    /// [`call_context_ident`](crate::spec::call_context_ident), and `self` with the call-site span
    /// that `quote!` gives it. Without a dispatch, the bridge calls the operation.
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
    /// Call the bridge through the trait from
    /// [`SpecContext::trait_path`](super::SpecContext::trait_path), as `<Self as Spec>::..`, since
    /// an extended spec may have an operation of the same name.
    /// [`bridge_ident`](crate::spec::bridge_ident) gives the bridge's name.
    #[must_use]
    pub fn with_route(mut self, route: TokenStream) -> Self {
        self.route = route;
        self
    }

    /// Sets the extra impls on the operation's marker type.
    ///
    /// They are items of a `const _` block beside the trait, where paths and types resolve as the
    /// trait writes them. Name the marker with
    /// [`SpecContext::marker_ty`](super::SpecContext::marker_ty): it is not in scope under its bare
    /// name. An impl for the marker of a generic trait has the parameters of
    /// [`SpecContext::generics`](super::SpecContext::generics), and a function in it gives its own
    /// parameters names that a trait is unlikely to use.
    #[must_use]
    pub fn with_op_impls(mut self, op_impls: TokenStream) -> Self {
        self.op_impls = op_impls;
        self
    }

    /// Checks that the client method of the operation `ident` calls the shape the operation has. A
    /// [`SpecShape::Message`] is the protocol's own, so any capability may carry it.
    pub(in crate::spec) fn check_client_shape(&self, ident: &Ident) -> syn::Result<()> {
        let called = self.client.as_ref().map(|client| client.capability.into());

        match called {
            Some(called) if self.shape != SpecShape::Message && self.shape != called => {
                Err(syn::Error::new(
                    ident.span(),
                    format!(
                        "the operation `{ident}` has the shape `{:?}`, but its client method \
                         calls `{called:?}`",
                        self.shape
                    ),
                ))
            }

            _ => Ok(()),
        }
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
