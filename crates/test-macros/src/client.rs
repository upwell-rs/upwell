//! The client methods of a test protocol's operation.

use quote::{format_ident, quote};
use syn::{Ident, Type, parse_quote};
use upwell_macros_core::client::{Capability, ClientMethod, transport_ident};

/// The client method `ident` of the operation called at `path`: it sends `input`, the tuple of the
/// parameters, or a stream of such tuples, and gives `output` or a stream of it.
pub(crate) fn method(
    ident: &Ident,
    path: String,
    capability: Capability,
    input: Type,
    (output, error): (&Type, &Type),
) -> ClientMethod {
    let method = ClientMethod::new(ident.clone(), path, capability, output.clone())
        .with_error_ty(quote!(#error));

    if is_streamed(capability) {
        method.with_req_item(input)
    } else {
        method.with_request(input)
    }
}

/// The sibling `<operation>_with_tag` of the client method `method`. It takes a `tag` after the
/// request and calls the path `<path>#<tag>`.
pub(crate) fn tagged(method: &ClientMethod) -> ClientMethod {
    let transport = transport_ident();
    let path = &method.path;
    let request = if is_streamed(method.capability) {
        quote!(input)
    } else {
        quote!(request)
    };
    let call = match method.capability {
        Capability::Unary => quote!(unary),
        Capability::ServerStreaming => quote!(server_stream),
        Capability::ClientStreaming => quote!(client_stream),
        Capability::BidiStreaming => quote!(bidi_stream),
    };
    let mut sibling = method
        .clone()
        .with_trailing_args(vec![(parse_quote!(tag), quote!(&str))])
        .with_override_body(quote! {
            let path = ::std::format!("{}#{}", #path, tag);

            #transport.#call(&path, #request).await
        });

    sibling.ident = format_ident!("{}_with_tag", method.ident);

    sibling
}

/// Whether a call with `capability` streams its request.
fn is_streamed(capability: Capability) -> bool {
    matches!(
        capability,
        Capability::ClientStreaming | Capability::BidiStreaming
    )
}
