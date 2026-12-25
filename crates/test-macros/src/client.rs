//! The client methods of a test protocol's operation.

use quote::{format_ident, quote};
use syn::{Ident, Type, parse_quote};
use upwell_macros_core::client::{Capability, ClientMethod};

/// The client method `ident` of the operation called at `path`: it sends `input`, the tuple of the
/// parameters, or a stream of such tuples, and gives `output` or a stream of it.
pub(crate) fn method(
    ident: &Ident,
    path: String,
    capability: Capability,
    input: Type,
    output: Type,
    error: &Type,
) -> ClientMethod {
    let method =
        ClientMethod::new(ident.clone(), path, capability, output).with_error_ty(quote!(#error));

    match capability {
        Capability::ClientStreaming | Capability::BidiStreaming => method.with_req_item(input),
        Capability::Unary | Capability::ServerStreaming => method.with_request(input),
    }
}

/// The sibling `<operation>_with_tag` of the client method `method`. It takes a `tag` after the
/// request and calls the path `<path>#<tag>`.
pub(crate) fn tagged(method: &ClientMethod) -> ClientMethod {
    let path = &method.path;
    let call = method.default_call(&quote!(&path));
    let mut sibling = method
        .clone()
        .with_trailing_args(vec![(parse_quote!(tag), quote!(&str))])
        .with_override_body(quote! {
            let path = ::std::format!("{}#{}", #path, tag);

            #call
        });

    sibling.ident = format_ident!("{}_with_tag", method.ident);

    sibling
}
