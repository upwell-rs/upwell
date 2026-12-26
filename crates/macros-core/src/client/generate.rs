//! The generated client block, its methods and their bounds.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Generics, Ident};

use crate::paths::Paths;

use super::form::{ClientForm, transport_ident, transport_param};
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

    client_methods(
        client_ident,
        methods,
        ClientForm::Field,
        &Generics::default(),
        paths,
    )
    .unwrap_or_default()
}

/// The `impl` block with `methods` for the client `client_ident` of a spec, which is the
/// `<Trait>ClientAt` the expansion hands a protocol, for every implementation and every holder of the
/// transport, or `None` without methods. `generics` are the parameters of the spec trait, from
/// [`SpecContext::generics`](crate::spec::SpecContext::generics). Whatever the features of this crate
/// are, there is a block.
///
/// A protocol renders its extra client methods with it, such as a `_with_headers` sibling of every
/// operation, in
/// [`ParseSpecMethod::extra_client_tokens`](crate::spec::ParseSpecMethod::extra_client_tokens).
/// They are then also on the client that an extending spec's accessor returns.
#[must_use]
pub fn spec_client_impl(
    client_ident: &Ident,
    methods: &[ClientMethod],
    generics: &Generics,
    paths: &Paths,
) -> Option<TokenStream> {
    client_methods(client_ident, methods, ClientForm::Holder, generics, paths).map(|block| {
        quote! {
            #[allow(dead_code)]
            #block
        }
    })
}

/// The `impl` block with `methods` for the client `client_ident` of the form `form`, whose trait has
/// the parameters `generics`, or `None` without methods.
fn client_methods(
    client_ident: &Ident,
    methods: &[ClientMethod],
    form: ClientForm,
    generics: &Generics,
    paths: &Paths,
) -> Option<TokenStream> {
    let header = form.impl_header(client_ident, generics, paths);
    let fns = methods
        .iter()
        .map(|method| client_method_tokens(method, form, paths));

    (!methods.is_empty()).then(|| {
        quote! {
            #header {
                #(#fns)*
            }
        }
    })
}

/// Renders a single [`ClientMethod`] into its `pub async fn` (signature, `where` bound and body)
/// for the `impl` block of a client of the form `form`. [`generate_client`] and
/// [`spec_client_impl`] write that block too.
///
/// The body starts by binding the transport to [`transport_ident`], so what a protocol writes in
/// the hint is the same in both forms.
#[must_use]
pub fn client_method_tokens(m: &ClientMethod, form: ClientForm, paths: &Paths) -> TokenStream {
    let ident = &m.ident;
    let attrs = &m.attrs;
    let transport = transport_ident();
    let transport_ty = transport_param();
    let held = form.transport();
    let MethodParts {
        args,
        ret,
        body,
        bounds,
    } = m.build(paths);

    quote! {
        #(#attrs)*
        #[allow(non_snake_case)]
        pub async fn #ident(#args) -> #ret
        where
            #bounds,
        {
            let #transport: &#transport_ty = #held;

            #body
        }
    }
}

/// The where-predicates a transport must meet to call `m`, as [`client_method_tokens`] writes them on
/// the generated method. Emit them where [`transport_param`] names the transport and the types of
/// `m` resolve.
pub fn client_method_bounds(m: &ClientMethod, paths: &Paths) -> TokenStream {
    m.build(paths).bounds
}

/// The conventional client struct name for a service type, `{Type}Client`.
pub fn client_ident(self_ident: &Ident) -> Ident {
    format_ident!("{}Client", self_ident)
}

/// The name of the client type of the spec `trait_ident` that has the implementation it calls as a
/// parameter, `{Trait}ClientAt`. `{Trait}Client` is the one for the spec's own address.
pub(crate) fn spec_client_ident(trait_ident: &Ident) -> Ident {
    format_ident!("{}ClientAt", trait_ident)
}
