use syn::{Item, ItemConst, TraitItemFn};

use super::*;
use crate::spec::OpTypes;
use crate::spec::extend::tests::{claimed, ledger_context};

/// An operation declared as `method` that takes `input`, gives `output` and cannot fail.
fn op(method: TraitItemFn, input: Type, output: Type) -> ClaimedOp {
    claimed(method, |mut op| {
        op.types = OpTypes::new(input, output, parse_quote!(::core::convert::Infallible));
        op
    })
}

/// The operation `create`, which takes `input` and gives nothing.
fn create(input: Type) -> ClaimedOp {
    op(
        parse_quote!(
            async fn create(&self);
        ),
        input,
        parse_quote!(()),
    )
}

/// The checks for `ops` in the spec `LedgerApi` with the parameters `generics`.
fn emitted(generics: Generics, ops: &[ClaimedOp]) -> Vec<ItemConst> {
    let cx = ledger_context().with_generics(generics);
    let file: syn::File =
        syn::parse2(checks(ops, &[parse_quote!(#[cfg(unix)])], &cx)).expect("the checks parse");

    file.items
        .into_iter()
        .map(|item| match item {
            Item::Const(item) => item,
            _ => panic!("a check is a constant"),
        })
        .collect()
}

/// What each of `checks` puts into the holder, as text.
fn checked(checks: &[ItemConst]) -> Vec<String> {
    checks
        .iter()
        .map(|check| {
            let text = check.to_token_stream().to_string();
            let (_, rest) = text
                .split_once("(_ : __UpwellCarries < ")
                .expect("the check has a parameter");

            rest.split_once(" >)")
                .expect("the parameter ends")
                .0
                .to_owned()
        })
        .collect()
}

#[test]
fn a_parameter_that_no_operation_carries_has_no_check() {
    let checks = emitted(
        parse_quote!(<T, const N: usize>),
        &[create(parse_quote!((u8, [u8; N])))],
    );

    assert!(checks.is_empty());
}

#[test]
fn a_parameter_that_is_carried_itself_is_checked_once_and_before_the_types_around_it() {
    let list = op(
        parse_quote!(
            async fn list(&self);
        ),
        parse_quote!((T,)),
        parse_quote!(Vec<T>),
    );
    let checks = emitted(
        parse_quote!(<T, K>),
        &[create(parse_quote!((u8, [(K, T); 2]))), list],
    );

    assert_eq!(checked(&checks), ["T", "Vec < T >", "K"]);
}

#[test]
fn the_types_around_a_parameter_are_checked_as_if_the_parameter_could_travel() {
    let checks = emitted(
        parse_quote!(<T>),
        &[create(parse_quote!((T,))), create(parse_quote!((T::Id,)))],
    );
    let assumed: Vec<bool> = checks
        .iter()
        .map(|check| {
            let expected = quote!(fn check<T: ::core::marker::Send + 'static>).to_string();

            check.to_token_stream().to_string().contains(&expected)
        })
        .collect();

    assert_eq!(checked(&checks), ["T", "T :: Id"]);
    assert_eq!(assumed, [false, true]);
}

#[test]
fn every_type_around_a_parameter_is_checked_once() {
    let checks = emitted(
        parse_quote!(<T>),
        &[
            create(parse_quote!((Vec<T>, T::Id, Vec<T>))),
            create(parse_quote!((Vec<T>,))),
        ],
    );

    assert_eq!(checked(&checks), ["Vec < T >", "T :: Id"]);
}

#[test]
fn a_conditional_operation_does_not_stand_for_the_others() {
    let conditional = op(
        parse_quote!(
            #[cfg(windows)]
            async fn create(&self);
        ),
        parse_quote!((T,)),
        parse_quote!(()),
    );
    let checks = emitted(
        parse_quote!(<T>),
        &[conditional, create(parse_quote!((Vec<T>,)))],
    );
    let attrs: Vec<String> = checks
        .iter()
        .map(|check| {
            let cfgs = check
                .attrs
                .iter()
                .filter(|attr| attr.path().is_ident("cfg"));

            quote!(#(#cfgs)*).to_string()
        })
        .collect();

    assert_eq!(checked(&checks), ["T", "Vec < T >"]);
    assert_eq!(
        attrs,
        [
            quote!(#[cfg(unix)] #[cfg(windows)]).to_string(),
            quote!(#[cfg(unix)]).to_string(),
        ]
    );
}

#[test]
fn a_check_asks_only_for_the_bounds_of_its_own_parameter() {
    let mut generics: Generics = parse_quote!(<K: Clone, V>);

    generics.where_clause = Some(parse_quote!(where V: Sync));

    let generics = others_can_travel(&generics, &parse_quote!(K));

    assert_eq!(
        generics.to_token_stream().to_string(),
        quote!(<K: Clone, V: ::core::marker::Send + 'static>).to_string()
    );
    assert_eq!(
        generics.where_clause.to_token_stream().to_string(),
        quote!(where V: Sync).to_string()
    );
}
