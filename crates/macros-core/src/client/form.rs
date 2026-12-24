//! The two forms of a generated client type.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::Ident;

/// The type parameter of a spec's client that holds the transport. The types of the operations
/// resolve in its scope, so it has a name no user type has.
pub(crate) const HOLDER_PARAM: &str = "__UpwellHolder";

/// The name of the variable that holds the transport, a `&C`, in the body of every generated client
/// method, with the call-site span. A protocol names the transport so in an
/// [`override_body`](super::ClientMethod::override_body) or a
/// [`request_builder`](super::ClientMethod::request_builder), which then works in both
/// [forms](ClientForm) of a client.
#[must_use]
pub fn transport_ident() -> Ident {
    Ident::new("__upwell_transport", Span::call_site())
}

/// How a client type holds its transport `C`, which decides the `impl` block of its methods and
/// how they reach the transport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClientForm {
    /// `{Service}Client<C>`, a type the protocol writes, with the transport in its field `0`.
    Field,
    /// `{Trait}Client<C, __UpwellHolder>`, the client of a spec, which owns or borrows the
    /// transport through `__UpwellHolder`, a `Borrow<C>`, in its field `0`.
    Holder,
}

impl ClientForm {
    /// The `impl` header for the client type `client_ident`, over every transport and holder.
    pub(super) fn impl_header(self, client_ident: &Ident) -> TokenStream {
        let holder = format_ident!("{HOLDER_PARAM}");

        match self {
            Self::Field => quote!(impl<C> #client_ident<C>),
            Self::Holder => quote! {
                impl<C, #holder: ::core::borrow::Borrow<C>> #client_ident<C, #holder>
            },
        }
    }

    /// The expression for the transport, a `&C`, inside a method of the client.
    pub(crate) fn transport(self) -> TokenStream {
        match self {
            Self::Field => quote!(&self.0),
            Self::Holder => {
                let holder = format_ident!("{HOLDER_PARAM}");

                quote!(<#holder as ::core::borrow::Borrow<C>>::borrow(&self.0))
            }
        }
    }
}
