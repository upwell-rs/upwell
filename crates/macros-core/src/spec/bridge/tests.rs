use proc_macro2::TokenStream;
use quote::ToTokens as _;

use super::*;
use crate::spec::SpecOp;
use crate::spec::extend::tests::{claimed, ledger_context};

/// The lints a bridge allows.
fn allowed() -> TokenStream {
    quote! {
        #[allow(
            deprecated,
            non_snake_case,
            unused_variables,
            clippy::all,
            clippy::pedantic
        )]
    }
}

/// The generated bridge of `op`.
fn bridge_text(op: ClaimedOp) -> String {
    call_bridge(op, &ledger_context())
        .expect("the bridge parses")
        .to_token_stream()
        .to_string()
}

#[test]
fn a_bridge_without_dispatch_calls_the_operation() {
    let op = claimed(
        parse_quote!(
            async fn record(&self, tx: RecordTx, note: String) -> Recorded;
        ),
        |op| op,
    );

    let allowed = allowed();

    assert_eq!(
        bridge_text(op),
        quote! {
            #[cfg(feature = "server")]
            #[doc(hidden)]
            #allowed
            fn __upwell_call_record(&self, cx: &mut Connection, tx: RecordTx, note: String)
                -> impl ::core::future::Future<Output = Recorded> + ::core::marker::Send
            {
                let _ = cx;

                <Self as LedgerApi>::record(self, tx, note)
            }
        }
        .to_string()
    );
}

#[test]
fn a_bridge_without_dispatch_calls_a_raw_operation_by_its_name() {
    let op = claimed(
        parse_quote!(
            async fn r#move(&self);
        ),
        |op| op,
    );

    let allowed = allowed();

    assert_eq!(
        bridge_text(op),
        quote! {
            #[cfg(feature = "server")]
            #[doc(hidden)]
            #allowed
            fn __upwell_call_move(&self, cx: &mut Connection)
                -> impl ::core::future::Future<Output = ()> + ::core::marker::Send
            {
                let _ = cx;

                <Self as LedgerApi>::r#move(self)
            }
        }
        .to_string()
    );
}

#[test]
fn a_bridge_runs_the_protocols_dispatch() {
    let op = claimed(
        parse_quote!(
            async fn r#move(&self, note: String) -> Moved {}
        ),
        |op| op.with_dispatch(quote!(cx.run(self).await)),
    );
    let block = async_fn_body(
        &op.sig,
        &parse_quote!(Moved),
        &parse_quote!({ cx.run(self).await }),
        Span::call_site(),
    );

    let allowed = allowed();

    assert_eq!(
        bridge_text(op),
        quote! {
            #[cfg(feature = "server")]
            #[doc(hidden)]
            #allowed
            fn __upwell_call_move(&self, cx: &mut Connection, note: String)
                -> impl ::core::future::Future<Output = Moved> + ::core::marker::Send
            #block
        }
        .to_string()
    );
}

#[test]
fn a_bridge_leaves_out_the_attributes_of_the_parameters() {
    let describe = |op: SpecOp| op.with_dispatch(quote!(cx.run(self).await));
    let annotated = claimed(
        parse_quote!(
            async fn sync(#[allow(unused)] &self, #[deny(unused_variables)] note: String);
        ),
        describe,
    );
    let plain = claimed(
        parse_quote!(
            async fn sync(&self, note: String);
        ),
        describe,
    );

    assert_eq!(bridge_text(annotated), bridge_text(plain));
}

#[test]
fn the_registration_lists_every_route() {
    let ops = [
        claimed(
            parse_quote!(
                async fn first(&self);
            ),
            |op| op.with_route(quote!(Route(1))),
        ),
        claimed(
            parse_quote!(
                async fn unrouted(&self);
            ),
            |op| op,
        ),
        claimed(
            parse_quote!(
                #[cfg(unix)]
                #[doc = "x"]
                async fn last(&self);
            ),
            |op| op.with_route(quote!(Route(2))),
        ),
    ];

    assert_eq!(
        registration_const(&ops, &ledger_context())
            .expect("the routes parse")
            .to_token_stream()
            .to_string(),
        quote! {
            #[cfg(feature = "server")]
            #[doc(hidden)]
            #[allow(deprecated)]
            const __UPWELL_ROUTES: &[Route] = &[Route(1), #[cfg(unix)] Route(2)];
        }
        .to_string()
    );
}

#[test]
fn a_bridge_repeats_the_operations_cfg() {
    let op = claimed(
        parse_quote!(
            #[cfg(unix)]
            async fn sync(&self);
        ),
        |op| op,
    );
    let bridge = call_bridge(op, &ledger_context()).expect("the bridge parses");
    let attrs = &bridge.attrs;
    let allowed = allowed();

    assert_eq!(
        quote!(#(#attrs)*).to_string(),
        quote!(#[cfg(unix)] #[cfg(feature = "server")] #[doc(hidden)] #allowed).to_string()
    );
}

#[test]
fn hidden_constants_come_before_the_methods_and_bridges_after() {
    let mut item: ItemTrait = parse_quote! {
        trait LedgerApi { type Tx; const LIMIT: u8; fn helper(&self); }
    };
    let ops = [claimed(
        parse_quote!(
            async fn record(&self);
        ),
        |op| op,
    )];

    add_items(
        &mut item,
        parse_quote!(DESCRIPTOR),
        ops.into(),
        &ledger_context(),
    )
    .expect("the items parse");

    let names: Vec<String> = item
        .items
        .iter()
        .map(|item| match item {
            TraitItem::Type(item) => item.ident.to_string(),
            TraitItem::Const(item) => item.ident.to_string(),
            TraitItem::Fn(item) => item.sig.ident.to_string(),
            _ => panic!("unexpected trait item"),
        })
        .collect();

    assert_eq!(
        names,
        [
            "Tx",
            "LIMIT",
            "__UPWELL_SPEC",
            "__UPWELL_SERVER",
            "__UPWELL_ROUTES",
            "helper",
            "__upwell_call_record"
        ]
    );
}

#[test]
fn tokens_of_the_protocol_that_do_not_parse_are_an_error() {
    let dispatch = claimed(
        parse_quote!(
            async fn record(&self);
        ),
        |op| op.with_dispatch(quote!(let)),
    );
    let route = claimed(
        parse_quote!(
            async fn record(&self);
        ),
        |op| op.with_route(quote!(, ,)),
    );

    assert!(call_bridge(dispatch, &ledger_context()).is_err());
    assert!(registration_const(&[route], &ledger_context()).is_err());
}

#[test]
fn the_names_of_the_other_hidden_constants_are_reserved() {
    let rejection = |registration: Ident| {
        let mut protocol = ledger_context().protocol;

        protocol.registration_ident = registration;

        reject_reserved_registration(&protocol)
            .err()
            .map(|error| error.to_string())
    };

    assert_eq!(rejection(parse_quote!(ROUTES)), None);
    assert_eq!(
        rejection(parse_quote!(SPEC)).as_deref(),
        Some("`SPEC` is reserved for the spec's descriptor")
    );
    assert_eq!(
        rejection(parse_quote!(SERVER)).as_deref(),
        Some("`SERVER` is reserved for the spec's `server` feature")
    );
}
