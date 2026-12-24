//! The generated client block, its methods and their bounds.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::Ident;

use crate::paths::Paths;

use super::form::ClientForm;
use super::method::{ClientMethod, MethodParts};

/// Emits a service's client *methods* into a single `impl<C> {Service}Client<C>` block, each
/// method carrying its own `where C: ..` bound (the capability + message codecs, or a hint
/// override). The `{Service}Client<C>` struct itself is emitted once by the component-variant
/// macro (e.g. the RPC `Router`); each impl-block macro contributes methods here, so multiple
/// blocks compose. A method is usable only when `C` satisfies its bound — an unsupported call
/// shape is a bound error at the call site, never a missing method at definition. Emits nothing
/// without the `client` feature or when no methods are contributed.
pub fn generate_client(
    client_ident: &Ident,
    methods: &[ClientMethod],
    paths: &Paths,
) -> TokenStream {
    if !cfg!(feature = "client") {
        return quote!();
    }

    client_methods(client_ident, methods, ClientForm::Field, paths).unwrap_or_default()
}

/// The `impl` block with `methods` for the client `client_ident` of the form `form`, whatever the
/// features of this crate, or `None` without methods.
pub(crate) fn client_methods(
    client_ident: &Ident,
    methods: &[ClientMethod],
    form: ClientForm,
    paths: &Paths,
) -> Option<TokenStream> {
    let header = form.impl_header(client_ident);
    let fns = methods.iter().map(|m| method_tokens(m, form, paths));

    (!methods.is_empty()).then(|| {
        quote! {
            #header {
                #(#fns)*
            }
        }
    })
}

/// Renders a single [`ClientMethod`] into its `pub async fn` (signature + `where` bound + body) for
/// an `impl<C> {Service}Client<C>` block. Factored out of [`generate_client`] so a protocol extension
/// can render an *extra* method it constructs (e.g. the axum HTTP `_with_headers` variant) with the
/// exact same capability machinery, keeping the rendering in one place.
///
/// The default body calls the transport in the client's field `0`. In the client of a spec that
/// is the transport only for `impl<C> {Trait}Client<C>`, the client that owns it.
pub fn client_method_tokens(m: &ClientMethod, paths: &Paths) -> TokenStream {
    method_tokens(m, ClientForm::Field, paths)
}

/// Renders `m` for a client of the form `form`.
fn method_tokens(m: &ClientMethod, form: ClientForm, paths: &Paths) -> TokenStream {
    let ident = &m.ident;
    let attrs = &m.attrs;
    let MethodParts {
        args,
        ret,
        body,
        bounds,
    } = m.build(paths, &form.transport());

    quote! {
        #(#attrs)*
        #[allow(non_snake_case)]
        pub async fn #ident(#args) -> #ret
        where
            #bounds,
        {
            #body
        }
    }
}

/// The where-predicates a transport `C` must meet to call `m`, as [`client_method_tokens`] writes
/// them on the generated method. Emit them where `C` names the transport and the types of `m`
/// resolve.
pub fn client_method_bounds(m: &ClientMethod, paths: &Paths) -> TokenStream {
    m.build(paths, &ClientForm::Field.transport()).bounds
}

/// The conventional client struct name for a service type, `{Type}Client`.
pub fn client_ident(self_ident: &Ident) -> Ident {
    format_ident!("{}Client", self_ident)
}
