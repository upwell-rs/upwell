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
    /// protocol's. `methods` are those of the operations that have a client method. Their
    /// [`attrs`](ClientMethod::attrs) hold the operations' docs and `#[cfg]` attributes, which an
    /// item for one method repeats. The crate roots are in [`SpecContext::paths`].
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
    fn spec_context(&mut self, item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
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
