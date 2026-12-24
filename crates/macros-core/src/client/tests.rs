use proc_macro2::TokenStream;
use quote::quote;
use syn::parse_quote;

use super::*;
use crate::paths::Paths;

/// A client method whose fields are all at their simplest.
pub(crate) fn record_client() -> ClientMethod {
    ClientMethod {
        ident: parse_quote!(record),
        path: "Ledger.record".into(),
        capability: Capability::Unary,
        request: None,
        encode_as: None,
        req_item: None,
        resp_item: None,
        response: parse_quote!(()),
        error_ty: None,
        extra_args: Vec::new(),
        request_envelope: None,
        request_builder: None,
        response_envelope: None,
        response_mapper: None,
        override_bounds: None,
        override_ret: None,
        override_body: None,
        trailing_args: Vec::new(),
        attrs: Vec::new(),
    }
}

/// The block of `methods` for the client type `LedgerClient` of the form `form`, as text.
fn block(methods: &[ClientMethod], form: ClientForm) -> String {
    client_methods(&parse_quote!(LedgerClient), methods, form, &Paths::upwell())
        .expect("there is a method")
        .to_string()
}

/// Whether the generated method of `method` has the where-clause `bounds`.
fn is_bounded_by(method: &ClientMethod, bounds: &TokenStream) -> bool {
    client_method_tokens(method, &Paths::upwell())
        .to_string()
        .contains(&quote!(where #bounds,).to_string())
}

#[test]
fn the_bounds_name_the_capability_and_the_codecs_of_every_shape() {
    let capabilities = [
        (
            Capability::Unary,
            quote! {
                C: ::upwell::client::Unary<Request<Req> = Req, Response<Resp> = Resp>
                    + ::upwell::client::Encodes<Req>
                    + ::upwell::client::Decodes<Resp>
            },
        ),
        (
            Capability::ServerStreaming,
            quote! {
                C: ::upwell::client::ServerStreaming
                    + ::upwell::client::Encodes<Req>
                    + ::upwell::client::Decodes<RespItem>
            },
        ),
        (
            Capability::ClientStreaming,
            quote! {
                C: ::upwell::client::ClientStreaming
                    + ::upwell::client::Encodes<ReqItem>
                    + ::upwell::client::Decodes<Resp>
            },
        ),
        (
            Capability::BidiStreaming,
            quote! {
                C: ::upwell::client::BidiStreaming
                    + ::upwell::client::Encodes<ReqItem>
                    + ::upwell::client::Decodes<RespItem>
            },
        ),
    ];

    for (capability, expected) in capabilities {
        let method = ClientMethod {
            capability,
            request: Some(parse_quote!(Req)),
            response: parse_quote!(Resp),
            req_item: Some(parse_quote!(ReqItem)),
            resp_item: Some(parse_quote!(RespItem)),
            ..record_client()
        };
        let bounds = client_method_bounds(&method, &Paths::upwell());

        assert_eq!(bounds.to_string(), expected.to_string());
        assert!(is_bounded_by(&method, &bounds));
    }
}

#[test]
fn the_bounds_are_those_a_protocol_overrides() {
    let method = ClientMethod {
        override_bounds: Some(quote!(C: HttpStreaming)),
        ..record_client()
    };
    let bounds = client_method_bounds(&method, &Paths::upwell());

    assert_eq!(bounds.to_string(), quote!(C: HttpStreaming).to_string());
    assert!(is_bounded_by(&method, &bounds));
}

#[test]
fn the_client_block_needs_a_method_and_the_feature() {
    let ident = parse_quote!(LedgerClient);
    let paths = Paths::upwell();
    let methods = [record_client()];
    let block =
        client_methods(&ident, &methods, ClientForm::Field, &paths).expect("there is a method");
    let generated = generate_client(&ident, &methods, &paths);

    assert!(client_methods(&ident, &[], ClientForm::Field, &paths).is_none());
    assert!(generate_client(&ident, &[], &paths).is_empty());

    if cfg!(feature = "client") {
        assert_eq!(generated.to_string(), block.to_string());
    } else {
        assert!(generated.is_empty());
    }
}

#[test]
fn every_shape_reaches_the_transport_as_the_client_form_holds_it() {
    let calls = [
        (Capability::Unary, quote!(unary("Ledger.record", ()))),
        (
            Capability::ServerStreaming,
            quote!(server_stream("Ledger.record", ())),
        ),
        (
            Capability::ClientStreaming,
            quote!(client_stream("Ledger.record", input)),
        ),
        (
            Capability::BidiStreaming,
            quote!(bidi_stream("Ledger.record", input)),
        ),
    ];

    for (capability, call) in calls {
        let methods = [ClientMethod {
            capability,
            ..record_client()
        }];
        let field = block(&methods, ClientForm::Field);
        let holder = block(&methods, ClientForm::Holder);

        for (block, transport) in [(field, quote!(self.0)), (holder, quote!(self.transport()))] {
            let body = quote!({ #transport.#call.await }).to_string();

            assert!(block.contains(&body), "{body} in {block}");
        }
    }
}

#[test]
fn the_block_is_written_for_every_holder_of_the_form() {
    let methods = [record_client()];
    let field = quote!(impl<C> LedgerClient<C>).to_string();
    let holder = quote! {
        impl<C, __UpwellHolder: ::core::borrow::Borrow<C>> LedgerClient<C, __UpwellHolder>
    }
    .to_string();

    assert!(block(&methods, ClientForm::Field).starts_with(&field));
    assert!(block(&methods, ClientForm::Holder).starts_with(&holder));
}

#[test]
fn a_body_the_protocol_overrides_is_kept_in_both_forms() {
    let methods = [ClientMethod {
        override_body: Some(quote!(self.transport().open().await)),
        ..record_client()
    }];
    let body = quote!({ self.transport().open().await }).to_string();

    assert!(block(&methods, ClientForm::Field).contains(&body));
    assert!(block(&methods, ClientForm::Holder).contains(&body));
}
