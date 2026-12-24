use quote::ToTokens;
use syn::parse_quote;

use super::*;
use crate::methods::spec_impl::expand::tests::Rpcs;

/// What the test protocol says about the methods of `item`.
fn classified(item: ItemImpl) -> Classified {
    classify(&mut Rpcs, &item, &Paths::upwell())
}

/// The messages of what is wrong with `method`.
fn messages(method: ImplItemFn) -> Vec<String> {
    classified(parse_quote!(impl LedgerApi for Ledger { #method }))
        .errors
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// The source text of `nodes`.
fn texts<T: ToTokens>(nodes: &[T]) -> Vec<String> {
    nodes
        .iter()
        .map(|node| node.to_token_stream().to_string())
        .collect()
}

#[test]
fn only_methods_with_context_parameters_are_described() {
    let classified = classified(parse_quote! {
        impl LedgerApi for Ledger {
            const LIMIT: u32 = 3;

            fn describe(&self, cx: u32) {}

            async fn record(&self, amount: u32, note: String, #[context] audit: Audit) {}
        }
    });
    let [None, None, Some(method)] = classified.methods.as_slice() else {
        panic!("only the last item has context parameters");
    };

    assert!(classified.errors.is_empty());
    assert_eq!(texts(&method.spec), ["u32", "String"]);
    assert_eq!(
        texts(
            &method
                .context
                .iter()
                .map(|param| &param.arg)
                .collect::<Vec<_>>()
        ),
        ["audit : Audit"]
    );
}

#[test]
fn every_context_parameter_before_a_spec_parameter_is_an_error() {
    let messages = messages(parse_quote! {
        async fn record(
            &self,
            #[context] first: Audit,
            #[context] second: Audit,
            amount: u32,
            #[context] third: Audit,
            note: String,
            #[context] last: Audit,
        ) {}
    });

    assert_eq!(
        messages,
        ["a context parameter must come after every parameter of the spec"; 3]
    );
}

#[test]
fn a_method_that_cannot_be_split_reports_each_reason() {
    let messages = messages(parse_quote! {
        fn record(#[cfg(unix)] amount: u32, #[context] audit: Audit) {}
    });

    assert_eq!(
        messages,
        [
            "a method with context parameters must be an `async fn`",
            "a method with context parameters must take `&self`",
            "an operation's parameter cannot be conditional",
        ]
    );
}

#[test]
fn every_conditional_attribute_on_a_split_method_is_an_error() {
    let messages = messages(parse_quote! {
        #[cfg_attr(unix, cfg(test))]
        async fn record(
            #[cfg(unix)] &self,
            #[cfg_attr(unix, cfg(test))] amount: u32,
            #[context] audit: Audit,
        ) {}
    });

    assert_eq!(
        messages,
        [
            "`cfg_attr` is not supported on a method with context parameters; use `#[cfg(..)]`",
            "an operation's parameter cannot be conditional",
            "an operation's parameter cannot be conditional",
        ]
    );
}

#[test]
fn a_parameter_the_protocol_rejects_is_reported_and_no_spec_parameter() {
    let classified = classified(parse_quote! {
        impl LedgerApi for Ledger {
            async fn record(&self, amount: u32, #[context(late)] audit: Audit) {}
        }
    });
    let [Some(method)] = classified.methods.as_slice() else {
        panic!("the method has a context parameter");
    };

    assert_eq!(classified.errors.len(), 1);
    assert_eq!(texts(&method.spec), ["u32"]);
}
