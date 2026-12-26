//! The two forms of a generated client type.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{Generics, Ident, TypeParam, parse_quote};

use crate::paths::Paths;

/// The type parameter of a generated client that is the transport. The types of the operations and
/// the parameters of a spec resolve in its scope, so it has a name no user type has.
const TRANSPORT_PARAM: &str = "__UpwellTransport";

/// The type parameter of a spec's client that holds the transport, named as
/// [`TRANSPORT_PARAM`] is.
const HOLDER_PARAM: &str = "__UpwellHolder";

/// The type parameter of a spec's client that is the implementation it calls, named as
/// [`TRANSPORT_PARAM`] is.
const INSTANCE_PARAM: &str = "__UpwellInstance";

/// The type parameter of every generated `impl` block of a client that is the transport, with the
/// call-site span. A protocol names the transport's type so in an
/// [`override_bounds`](super::ClientMethod::override_bounds) or an
/// [`override_ret`](super::ClientMethod::override_ret), in both [forms](ClientForm) of a client.
#[must_use]
pub fn transport_param() -> Ident {
    format_ident!("{TRANSPORT_PARAM}")
}

/// The type parameter of a spec's client that is what it holds the transport through.
pub(crate) fn holder_param() -> Ident {
    format_ident!("{HOLDER_PARAM}")
}

/// The type parameter of a spec's client that is the implementation it calls, a `SpecInstance`.
pub(crate) fn instance_param() -> Ident {
    format_ident!("{INSTANCE_PARAM}")
}

/// `generics` with `instance`, the parameter of the implementation, after its own.
pub(crate) fn with_instance(generics: &Generics, instance: TypeParam) -> Generics {
    let mut generics = generics.clone();

    generics.params.push(instance.into());

    generics
}

/// `generics` with the transport's parameter after its own.
pub(crate) fn with_transport(generics: &Generics) -> Generics {
    let transport = transport_param();
    let mut generics = generics.clone();

    generics.params.push(parse_quote!(#transport));

    generics
}

/// `generics` with the transport's parameter and `holder`, the holder's, after its own.
pub(crate) fn with_holder(generics: &Generics, holder: TypeParam) -> Generics {
    let mut generics = with_transport(generics);

    generics.params.push(holder.into());

    generics
}

/// The parameters of an `impl` block for the client of a spec whose trait has the parameters
/// `generics`: those, the `SpecInstance` it calls, the transport and its holder, a `Borrow` of the
/// transport. The block is for `<Trait>ClientAt`, which has them all. A protocol splits them with
/// [`Generics::split_for_impl`] for a block that [`spec_client_impl`](super::spec_client_impl)
/// cannot write.
#[must_use]
pub fn spec_client_generics(generics: &Generics, paths: &Paths) -> Generics {
    let instance = instance_param();
    let spec_instance = paths.core("spec::SpecInstance");
    let transport = transport_param();
    let holder = holder_param();

    with_holder(
        &with_instance(generics, parse_quote!(#instance: #spec_instance)),
        parse_quote!(#holder: ::core::borrow::Borrow<#transport>),
    )
}

/// The name of the variable that holds the transport, a reference to it, in the body of every
/// generated client method, with the call-site span. A protocol names the transport so in an
/// [`override_body`](super::ClientMethod::override_body) or a
/// [`request_builder`](super::ClientMethod::request_builder), which then works in both
/// [forms](ClientForm) of a client.
#[must_use]
pub fn transport_ident() -> Ident {
    Ident::new("__upwell_transport", Span::call_site())
}

/// How a client type holds its transport, which decides the `impl` block of its methods and how they
/// reach the transport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClientForm {
    /// `{Service}Client<C>`, a type the protocol writes, with the transport in its field `0`.
    Field,
    /// `{Trait}ClientAt<.., I, C, H>`, the client of a spec, which has the parameters of the trait
    /// first and then the `SpecInstance` it calls. It owns or borrows the transport through `H`, a `Borrow<C>`, in its field `0`.
    Holder,
}

impl ClientForm {
    /// The `impl` header for the client type `client_ident`, over every transport and holder. A
    /// spec's client has the parameters `generics` of its trait before those.
    pub(super) fn impl_header(
        self,
        client_ident: &Ident,
        generics: &Generics,
        paths: &Paths,
    ) -> TokenStream {
        let generics = match self {
            Self::Field => with_transport(generics),
            Self::Holder => spec_client_generics(generics, paths),
        };
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

        quote!(impl #impl_generics #client_ident #ty_generics #where_clause)
    }

    /// The expression for the transport, a reference to it, inside a method of the client.
    pub(crate) fn transport(self) -> TokenStream {
        match self {
            Self::Field => quote!(&self.0),
            Self::Holder => {
                let transport = transport_param();
                let holder = holder_param();

                quote!(<#holder as ::core::borrow::Borrow<#transport>>::borrow(&self.0))
            }
        }
    }
}
