use quote::ToTokens as _;
use syn::{Item, ItemMod, TraitItemFn};

use super::*;
use crate::paths::Paths;
use crate::spec::extend::tests::{record_client, rpc_protocol};
use crate::spec::{SpecOp, SpecShape, lower};

fn context() -> SpecContext {
    SpecContext::new(parse_quote!(LedgerApi), Paths::upwell(), rpc_protocol())
}

/// `method`, lowered and claimed as an operation described by `describe`.
fn claimed(mut method: TraitItemFn, describe: impl FnOnce(SpecOp) -> SpecOp) -> ClaimedOp {
    let params = lower::lower_method(&mut method).expect("the method is an operation");
    let op = SpecOp::new(record_client(), SpecShape::Unary);

    ClaimedOp::new(&method, params, describe(op))
}

/// The items emitted beside `item`, whose operations are `ops`, parsed.
fn emitted(item: ItemTrait, ops: &[ClaimedOp]) -> syn::Result<syn::File> {
    let module = module_ident(None, &item.ident)?;
    let identity = SpecIdentity::new(None, None, None, Vec::new(), &item);

    syn::parse2(items(&item, &module, &identity, ops, &context())?)
}

/// The module among the items of `file`.
fn module_of(file: &syn::File) -> &ItemMod {
    file.items
        .iter()
        .find_map(|item| match item {
            Item::Mod(module) => Some(module),
            _ => None,
        })
        .expect("there is a module")
}

/// The structs of the module of `file`, as text.
fn structs_of(file: &syn::File) -> Vec<String> {
    module_of(file)
        .content
        .iter()
        .flat_map(|(_, items)| items)
        .filter_map(|item| match item {
            Item::Struct(marker) => Some(marker.to_token_stream().to_string()),
            _ => None,
        })
        .collect()
}

/// The trait impls among the items of `file`.
fn trait_impls(file: &syn::File) -> Vec<&ItemImpl> {
    file.items
        .iter()
        .filter_map(|item| match item {
            Item::Impl(item) if item.trait_.is_some() => Some(item),
            _ => None,
        })
        .collect()
}

#[test]
fn every_operation_has_a_marker_with_its_docs() {
    let ops = [
        claimed(
            parse_quote!(
                #[doc = " Records."]
                async fn record_tx(&self);
            ),
            |op| op,
        ),
        claimed(
            parse_quote!(
                async fn flush(&self) {}
            ),
            |op| op,
        ),
    ];
    let file = emitted(
        parse_quote!(
            pub trait LedgerApi {}
        ),
        &ops,
    )
    .expect("the module is emitted");

    assert_eq!(module_of(&file).ident, "ledger_api");
    assert_eq!(
        structs_of(&file),
        [
            quote!(
                #[doc = " Records."]
                #[allow(dead_code)]
                pub struct RecordTx;
            )
            .to_string(),
            quote!(
                #[allow(dead_code)]
                pub struct Flush;
            )
            .to_string(),
            quote!(
                #[doc(hidden)]
                pub struct __UpwellSpec;
            )
            .to_string(),
        ]
    );
}

#[test]
fn a_marker_implements_operation_with_the_protocols_types() {
    let ops = [claimed(
        parse_quote!(
            async fn record(&self);
        ),
        |op| {
            op.with_input(quote!(RecordTx))
                .with_output(quote!(Recorded))
                .with_error(quote!(LedgerError))
        },
    )];
    let file = emitted(
        parse_quote!(
            trait LedgerApi {}
        ),
        &ops,
    )
    .expect("the module is emitted");
    let [operation] = trait_impls(&file)[..] else {
        panic!("there is one trait impl");
    };

    assert_eq!(
        operation.to_token_stream().to_string(),
        quote! {
            impl ::upwell::spec::Operation for ledger_api::Record {
                const NAME: &'static str = "record";
                const SHAPE: ::upwell::spec::Shape = ::upwell::spec::Shape::Unary;
                type Input = RecordTx;
                type Output = Recorded;
                type Error = LedgerError;
            }
        }
        .to_string()
    );
}

#[test]
fn the_protocols_impls_share_a_block_with_the_marker_and_the_conditions() {
    let ops = [claimed(
        parse_quote!(
            #[cfg(unix)]
            async fn record(&self);
        ),
        |op| op.with_op_impls(quote!(impl Record {} impl Marked for Record {})),
    )];
    let file = emitted(
        parse_quote!(
            #[cfg(test)]
            trait LedgerApi {}
        ),
        &ops,
    )
    .expect("the module is emitted");
    let block = quote! {
        #[cfg(test)]
        #[cfg(unix)]
        const _: () = {
            #[allow(unused_imports)]
            use ledger_api::Record;

            impl Record {}
            impl Marked for Record {}
        };
    };

    let text = file.to_token_stream().to_string();

    assert!(text.contains(&block.to_string()), "{text}");
}

#[test]
fn the_hidden_constant_and_the_module_follow_the_traits_visibility() {
    let file = emitted(
        parse_quote!(
            pub(crate) trait LedgerApi {}
        ),
        &[],
    )
    .expect("the module is emitted");
    let constant = quote! {
        #[doc(hidden)]
        #[allow(non_upper_case_globals, dead_code)]
        pub(crate) const LedgerApi: &'static ::upwell::spec::SpecDescriptor = &ledger_api::SPEC;
    };

    assert!(matches!(module_of(&file).vis, Visibility::Restricted(_)));
    assert!(
        file.to_token_stream()
            .to_string()
            .ends_with(&constant.to_string())
    );
}

#[test]
fn inner_visibility_reaches_as_far_as_the_traits() {
    let cases: [(Visibility, Visibility); 6] = [
        (parse_quote!(pub), parse_quote!(pub)),
        (parse_quote!(pub(crate)), parse_quote!(pub(crate))),
        (
            parse_quote!(pub(in crate::a)),
            parse_quote!(pub(in crate::a)),
        ),
        (Visibility::Inherited, parse_quote!(pub(super))),
        (parse_quote!(pub(self)), parse_quote!(pub(super))),
        (parse_quote!(pub(super)), parse_quote!(pub(in super::super))),
    ];

    for (beside, inside) in cases {
        assert_eq!(
            inner_visibility(&beside).to_token_stream().to_string(),
            inside.to_token_stream().to_string()
        );
    }
}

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
fn a_trait_named_after_a_path_keyword_needs_ops() {
    let error = module_ident(None, &parse_quote!(Super)).expect_err("`super` is a path");

    assert_eq!(
        error.to_string(),
        "`super` cannot name a module; name it with `ops = ..`"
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
