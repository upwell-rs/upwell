use syn::parse_quote;

use super::*;
use crate::spec::extend::tests::claimed;

#[test]
fn a_marker_is_named_in_pascal_case() {
    let marker = marker_ident(&parse_quote!(r#record_tx)).expect("it names a marker");

    assert_eq!(marker, "RecordTx");
}

#[test]
fn a_name_without_a_marker_is_rejected() {
    for name in [parse_quote!(__), parse_quote!(self_)] {
        let error = marker_ident(&name).expect_err("it names no marker");

        assert!(error.to_string().contains("is not a marker type name"));
    }
}

#[test]
fn the_module_is_named_by_ops_or_after_the_trait() {
    let named = |ops, trait_ident| {
        module_ident(ops, &trait_ident)
            .expect("it names a module")
            .to_string()
    };

    assert_eq!(named(None, parse_quote!(LedgerApi)), "ledger_api");
    assert_eq!(named(None, parse_quote!(Match)), "r#match");
    assert_eq!(named(None, parse_quote!(Gen)), "r#gen");
    assert_eq!(
        named(Some(parse_quote!(ledger_ops)), parse_quote!(Super)),
        "ledger_ops"
    );
}

#[test]
fn a_trait_whose_name_cannot_name_a_module_needs_ops() {
    for (trait_ident, name) in [
        (parse_quote!(Super), "super"),
        (parse_quote!(Crate), "crate"),
        (parse_quote!(Self_), "self"),
        (parse_quote!(__), "__"),
        (parse_quote!(_1), "1"),
    ] {
        let error = module_ident(None, &trait_ident).expect_err("it names no module");

        assert_eq!(
            error.to_string(),
            format!("`{name}` cannot name a module; name it with `ops = ..`")
        );
    }
}

#[test]
fn a_module_cannot_have_the_traits_name() {
    let cases: [(Option<Ident>, Ident); 3] = [
        (None, parse_quote!(greeter)),
        (Some(parse_quote!(Greeter)), parse_quote!(Greeter)),
        (Some(parse_quote!(r#Greeter)), parse_quote!(Greeter)),
    ];

    for (ops, trait_ident) in cases {
        let error = module_ident(ops, &trait_ident).expect_err("the name is taken");

        assert_eq!(
            error.to_string(),
            format!(
                "the module of the spec would have the trait's name `{trait_ident}`; name it \
                 with `ops = ..`"
            )
        );
    }
}

#[test]
fn an_operation_cannot_take_a_name_of_the_module() {
    let ops = [claimed(
        parse_quote!(
            async fn s_p_e_c(&self);
        ),
        |op| op,
    )];

    let error = markers(&ops).expect_err("the name is taken");

    assert_eq!(
        error.to_string(),
        "`s_p_e_c` cannot name an operation: `SPEC` is the spec's descriptor"
    );
}

#[test]
fn two_operations_with_one_marker_name_are_rejected() {
    let ops = [
        claimed(
            parse_quote!(
                async fn record_tx(&self);
            ),
            |op| op,
        ),
        claimed(
            parse_quote!(
                #[cfg(unix)]
                async fn record__tx(&self);
            ),
            |op| op,
        ),
    ];

    let error = markers(&ops).expect_err("the names collide");

    assert_eq!(
        error.to_string(),
        "the operations `record_tx` and `record__tx` would both have the marker `RecordTx`"
    );
}

#[test]
fn conditional_operations_may_share_a_marker_name() {
    let ops = [
        claimed(
            parse_quote!(
                #[cfg(unix)]
                async fn record(&self);
            ),
            |op| op,
        ),
        claimed(
            parse_quote!(
                #[cfg(not(unix))]
                async fn record(&self);
            ),
            |op| op,
        ),
    ];

    assert_eq!(markers(&ops).map(|markers| markers.len()).ok(), Some(2));
}
