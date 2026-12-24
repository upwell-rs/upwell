//! The two forms of a generated client type.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::Ident;

/// The type parameter of a spec's client that holds the transport. The types of the operations
/// resolve in its scope, so it has a name no user type has.
pub(crate) const HOLDER_PARAM: &str = "__UpwellHolder";

/// How a client type holds its transport `C`, which decides the `impl` block of its methods and
/// how they reach the transport.
#[derive(Clone, Copy)]
pub(crate) enum ClientForm {
    /// `{Service}Client<C>`, a type the protocol writes, with the transport in its field `0`.
    Field,
    /// `{Trait}Client<C, __UpwellHolder>`, the client of a spec, which owns or borrows the
    /// transport through [`HOLDER_PARAM`], a `Borrow<C>`, and gives it with `transport()`.
    Holder,
}

impl ClientForm {
    /// The `impl` header for the client type `client_ident`, over every transport and holder.
    pub(crate) fn impl_header(self, client_ident: &Ident) -> TokenStream {
        let holder = format_ident!("{HOLDER_PARAM}");

        match self {
            Self::Field => quote!(impl<C> #client_ident<C>),
            Self::Holder => quote! {
                impl<C, #holder: ::core::borrow::Borrow<C>> #client_ident<C, #holder>
            },
        }
    }

    /// The expression for the transport inside a method of the client.
    pub(super) fn transport(self) -> TokenStream {
        match self {
            Self::Field => quote!(self.0),
            Self::Holder => quote!(self.transport()),
        }
    }
}
