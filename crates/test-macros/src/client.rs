//! The client methods of a test protocol's operation.
//!
//! A client method calls `<address>.<operation>`, where the address is that of the implementation the
//! client's type names.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::ext::IdentExt as _;
use syn::{Ident, Type, parse_quote};
use upwell_macros_core::client::{Capability, ClientMethod};
use upwell_macros_core::spec::SpecContext;

/// The client method of the operation `op`: it sends `input`, the tuple of the parameters, or a
/// stream of such tuples, and gives `output` or a stream of it.
pub(crate) fn method(
    op: &Ident,
    capability: Capability,
    input: Type,
    output: Type,
    error: &Type,
    cx: &SpecContext,
) -> ClientMethod {
    let name = op.unraw().to_string();
    let method =
        ClientMethod::new(op.clone(), name, capability, output).with_error_ty(quote!(#error));
    let method = match capability {
        Capability::ClientStreaming | Capability::BidiStreaming => method.with_req_item(input),
        Capability::Unary | Capability::ServerStreaming => method.with_request(input),
    };
    let body = call_at(&path(&method, cx), &method);

    method.with_override_body(body)
}

/// The sibling `<operation>_with_tag` of the client method `method`. It takes a `tag` after the
/// request and calls the path `<path>#<tag>`.
pub(crate) fn tagged(method: &ClientMethod, cx: &SpecContext) -> ClientMethod {
    let path = path(method, cx);
    let body = call_at(&quote!(::std::format!("{}#{}", #path, tag)), method);
    let mut sibling = method
        .clone()
        .with_trailing_args(vec![(parse_quote!(tag), quote!(&str))])
        .with_override_body(body);

    sibling.ident = format_ident!("{}_with_tag", method.ident);

    sibling
}

/// The expression for the path that `method` calls, a `String`.
fn path(method: &ClientMethod, cx: &SpecContext) -> TokenStream {
    let address = cx.instance_address();
    let name = &method.path;

    quote!(::std::format!("{}.{}", #address, #name))
}

/// The body of a client method that makes the call of `method` at `path`.
fn call_at(path: &TokenStream, method: &ClientMethod) -> TokenStream {
    let call = method.default_call(&quote!(&path));

    quote! {
        let path = #path;

        #call
    }
}
