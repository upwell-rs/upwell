//! The protocol author's seam: what a protocol hands the spec expansion, and what it gets back.

use proc_macro2::TokenStream;
use syn::{Ident, ItemTrait, LitStr, TraitItemFn};

use crate::client::{Capability, ClientMethod};
use crate::extend::NoExt;
use crate::paths::Paths;

#[cfg(test)]
mod tests;

/// What the framework knows about the spec trait while its methods are parsed.
pub struct SpecContext {
    /// The spec trait's name.
    pub trait_ident: Ident,
    /// The resolved crate roots.
    pub paths: Paths,
    /// The protocol's call context, from [`SpecProtocol::call_context`].
    pub call_context: syn::Type,
    /// The protocol's registration type, from [`SpecProtocol::registration_ty`].
    pub registration_ty: syn::Type,
    /// The registration constant's name part, from [`SpecProtocol::registration_ident`].
    pub registration_ident: Ident,
    /// The protocol's operation trait, from [`SpecProtocol::op_trait`].
    pub op_trait: Option<syn::Path>,
    /// The trait's `#[doc]` attributes.
    pub docs: Vec<syn::Attribute>,
}

/// A protocol's description of one operation it claims.
pub struct SpecOp {
    /// The client method that calls the operation.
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

    /// Extra tokens the protocol emits alongside the generated client, as
    /// [`ParseMethod::extra_client_tokens`](crate::ParseMethod::extra_client_tokens) does.
    /// Empty by default.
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

/// The protocol-wide facts a [`ParseSpecMethod`] supplies for a spec.
pub struct SpecProtocol {
    /// The protocol's name.
    pub name: LitStr,
    /// The type of the context an operation is called with on the server.
    pub call_context: syn::Type,
    /// The type of the registration constant.
    pub registration_ty: syn::Type,
    /// The `<REGISTRATION>` part of the `__UPWELL_<REGISTRATION>` constant, such as `ROUTES`.
    pub registration_ident: Ident,
    /// The trait the protocol's operation markers implement, if it has one.
    pub op_trait: Option<syn::Path>,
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
