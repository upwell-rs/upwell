//! The trait a protocol implements to lower a spec trait, and the facts it supplies.

use proc_macro2::TokenStream;
use syn::{Ident, ItemTrait, LitStr, TraitItemFn};

use crate::client::ClientMethod;
use crate::extend::NoExt;
use crate::paths::Paths;

use super::{SpecContext, SpecOp};

/// A protocol's lowering of a spec trait, the spec-side analogue of
/// [`ParseMethod`](crate::ParseMethod).
pub trait ParseSpecMethod: Default {
    /// Describes the protocol for the trait `item`. Asked once, before any method is parsed, so
    /// the extension can keep what it reads from the trait for the methods.
    fn spec_context(&mut self, item: &ItemTrait, paths: &Paths) -> syn::Result<SpecProtocol>;

    /// Describes the operation `method`, stripping the protocol's marker attributes.
    ///
    /// Asked once for every trait method that carries one of the
    /// [`SpecProtocol::markers`], in order. A method without one is no operation: the protocol is
    /// not asked about it, and the expansion emits it as it was written. The method's form is
    /// checked after this returns, so `method` may be no valid operation, such as a sync one.
    fn parse_spec_method(
        &mut self,
        method: &mut TraitItemFn,
        cx: &SpecContext,
    ) -> syn::Result<SpecOp>;

    /// Extra items the protocol emits beside the spec trait, alongside the generated client
    /// `client_ident`. Empty by default.
    ///
    /// Unlike those of
    /// [`ParseMethod::extra_client_tokens`](crate::ParseMethod::extra_client_tokens), the items
    /// are compiled only with the `client` feature of the spec crate; any other gating is the
    /// protocol's. `methods` are those of the operations that have a client method. Their
    /// [`attrs`](ClientMethod::attrs) hold the operations' docs, `#[cfg]` and `#[deprecated]`
    /// attributes, which an item for one method repeats. The crate roots are in [`SpecContext::paths`].
    ///
    /// `client_ident` is the client type `<Trait>ClientAt<.., I, C, H = C>`, with the parameters of the
    /// trait first. It calls the implementation `I`, a `SpecInstance` whose address
    /// [`SpecContext::instance_address`] gives, and holds its transport `C` through `H`. Render extra methods with
    /// [`spec_client_impl`](crate::client::spec_client_impl), which writes them for every
    /// implementation and every holder, so that they are also on the client an extending spec's
    /// accessor gives. Items of an impl for `<Trait>ClientAt<.., I, C>` are only on a client that owns
    /// its transport.
    ///
    /// Items that need another form are written in an `impl` with the parameters of
    /// [`spec_client_generics`](crate::client::spec_client_generics) and reach the transport through
    /// the client's `SpecClient` impl. There [`transport_param`](crate::client::transport_param)
    /// names the transport's type. A plain name such as `C` or `H` would hide an operation's type
    /// or a parameter of the trait.
    fn extra_client_tokens(
        &self,
        cx: &SpecContext,
        client_ident: &Ident,
        methods: &[ClientMethod],
    ) -> TokenStream {
        let _ = (cx, client_ident, methods);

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
    /// The names of the attributes that mark a trait method as an operation. See
    /// [`with_markers`](Self::with_markers).
    pub markers: Vec<String>,
}

impl SpecProtocol {
    /// Describes the protocol `name`, whose operations are called on the server with a
    /// `call_context`. A protocol crate calls this from [`ParseSpecMethod::spec_context`].
    ///
    /// `registration` is the `<REGISTRATION>` name part of the registration constant and the
    /// constant's type. A protocol that has a trait for its operation markers implements it
    /// through [`SpecOp::with_op_impls`].
    ///
    /// There are no markers, so a spec of the protocol has no operations until
    /// [`with_markers`](Self::with_markers) names them.
    #[must_use]
    pub fn new(name: LitStr, call_context: syn::Type, registration: (Ident, syn::Type)) -> Self {
        let (registration_ident, registration_ty) = registration;

        Self {
            name,
            call_context,
            registration_ty,
            registration_ident,
            markers: Vec::new(),
        }
    }

    /// Sets the names of the attributes that mark a trait method as an operation, such as `get`
    /// and `post` for `#[get("/x")]` and `#[post("/x")]`. One of them is enough.
    ///
    /// Name every attribute of the protocol that belongs on an operation: one that is left out
    /// stays on a method that carries no other, where the compiler does not know it. An attribute
    /// is matched by its bare name, not by a path such as `#[http::get]` and not inside a
    /// `cfg_attr`.
    #[must_use]
    pub fn with_markers(mut self, markers: &[&str]) -> Self {
        self.markers = markers.iter().map(ToString::to_string).collect();
        self
    }

    /// Whether `method` carries an attribute that marks it as an operation.
    pub(in crate::spec) fn marks(&self, method: &TraitItemFn) -> bool {
        method
            .attrs
            .iter()
            .any(|attr| self.markers.iter().any(|name| attr.path().is_ident(name)))
    }
}

impl ParseSpecMethod for NoExt {
    fn spec_context(&mut self, item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
        Err(no_protocol(&item.ident))
    }

    fn parse_spec_method(
        &mut self,
        method: &mut TraitItemFn,
        _cx: &SpecContext,
    ) -> syn::Result<SpecOp> {
        Err(no_protocol(&method.sig.ident))
    }
}

/// The error for a spec without a protocol, at `ident`.
fn no_protocol(ident: &Ident) -> syn::Error {
    syn::Error::new(ident.span(), "`#[spec]` needs a protocol")
}
