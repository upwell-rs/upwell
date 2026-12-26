use quote::quote;
use syn::parse_quote;

use super::*;

/// The error of lowering `method`.
fn rejection(method: TraitItemFn) -> String {
    let mut method = method;

    lower_method(&mut method)
        .err()
        .expect("the method is no operation")
        .to_string()
}

#[test]
fn a_required_operation_returns_a_send_future() {
    let mut method = parse_quote! {
        #[doc = " Records it."]
        async fn record(&self, tx: RecordTx, note: &str) -> Result<Recorded, LedgerError>;
    };
    let lowered = lower_method(&mut method).expect("the method is an operation");

    assert_eq!(lowered.params, ["tx", "note"]);
    assert_eq!(
        lowered.output.to_token_stream().to_string(),
        quote!(Result<Recorded, LedgerError>).to_string()
    );
    assert_eq!(
        method.to_token_stream().to_string(),
        quote! {
            #[doc = " Records it."]
            fn record(&self, tx: RecordTx, note: &str)
                -> impl ::core::future::Future<Output = Result<Recorded, LedgerError> >
                    + ::core::marker::Send;
        }
        .to_string()
    );
}

#[test]
fn a_provided_operation_keeps_its_body() {
    let mut method: TraitItemFn = parse_quote! {
        async fn ping(&self, #[expect(unused_variables)] note: String) { self.touch().await; }
    };
    let body = method.default.as_ref().expect("the method has a body");
    let block = body::async_fn_body(&method.sig, &parse_quote!(()), body, method.span());

    lower_method(&mut method).expect("the method is an operation");

    assert_eq!(
        method.to_token_stream().to_string(),
        quote! {
            fn ping(&self, note: String)
                -> impl ::core::future::Future<Output = ()> + ::core::marker::Send
            #block
        }
        .to_string()
    );
}

#[test]
fn lifetimes_are_kept() {
    let mut method = parse_quote! {
        async fn find<'a>(&'a self, name: &'a str) -> &'a str;
    };

    lower_method(&mut method).expect("the method is an operation");

    assert!(
        method
            .to_token_stream()
            .to_string()
            .starts_with(&quote!(fn find<'a>(&'a self, name: &'a str)).to_string())
    );
}

#[test]
fn a_parameter_must_be_a_plain_name() {
    let expected = "a parameter of an operation must have the form `name: Type`";

    for method in [
        parse_quote!(
            async fn add(&self, (a, b): (u8, u8));
        ),
        parse_quote!(
            async fn add(&self, _: u8);
        ),
        parse_quote!(
            async fn add(&self, mut a: u8) {}
        ),
        parse_quote!(
            async fn add(&self, ref a: u8) {}
        ),
        parse_quote!(
            async fn add(&self, a @ 1: u8) {}
        ),
    ] {
        assert_eq!(rejection(method), expected);
    }
}

#[test]
fn the_name_of_the_call_context_is_reserved() {
    assert_eq!(
        rejection(parse_quote!(
            async fn add(&self, cx: u8);
        )),
        "a parameter of an operation cannot be named `cx`, which is the call context"
    );
}

#[test]
fn the_raw_name_of_the_call_context_is_reserved() {
    assert_eq!(
        rejection(parse_quote!(
            async fn add(&self, r#cx: u8);
        )),
        "a parameter of an operation cannot be named `cx`, which is the call context"
    );
}

#[test]
fn an_unsafe_operation_is_rejected() {
    assert_eq!(
        rejection(parse_quote!(
            async unsafe fn add(&self);
        )),
        "an operation cannot be `unsafe`"
    );
}

#[test]
fn an_operation_with_an_abi_is_rejected() {
    assert_eq!(
        rejection(parse_quote!(
            async extern "C" fn add(&self);
        )),
        "an operation cannot have an ABI"
    );
}

#[test]
fn an_operation_with_a_where_clause_is_rejected() {
    for method in [
        parse_quote!(
            async fn add(&self)
            where
                Self: Clone;
        ),
        parse_quote!(
            async fn add<'a, 'b>(&'a self, note: &'b str)
            where
                'b: 'a,
            {
            }
        ),
    ] {
        assert_eq!(
            rejection(method),
            "an operation cannot have a `where` clause"
        );
    }
}

#[test]
fn an_operation_with_cfg_attr_is_rejected() {
    assert_eq!(
        rejection(parse_quote!(
            #[cfg_attr(unix, cfg(any()))]
            async fn add(&self);
        )),
        "`cfg_attr` is not supported on an operation; use `#[cfg(..)]`"
    );
}

#[test]
fn a_conditional_parameter_is_rejected() {
    for method in [
        parse_quote!(
            async fn add(&self, #[cfg(unix)] extra: u8);
        ),
        parse_quote!(
            async fn add(&self, #[cfg_attr(unix, cfg(any()))] extra: u8);
        ),
        parse_quote!(
            async fn add(#[cfg(unix)] &self);
        ),
    ] {
        assert_eq!(
            rejection(method),
            "an operation's parameter cannot be conditional"
        );
    }
}

#[test]
fn an_impl_trait_in_a_parameter_type_is_rejected() {
    for method in [
        parse_quote!(
            async fn put(&self, value: impl Into<String>);
        ),
        parse_quote!(
            async fn put(&self, value: Vec<(u8, impl Into<String>)>);
        ),
    ] {
        assert_eq!(
            rejection(method),
            "an operation cannot have type or const parameters"
        );
    }
}

#[test]
fn an_impl_trait_in_the_return_type_is_rejected() {
    for method in [
        parse_quote!(
            async fn name(&self) -> impl Display + Send + 'static;
        ),
        parse_quote!(
            async fn name(&self) -> Result<impl Display + Send + 'static, Missing>;
        ),
    ] {
        assert_eq!(rejection(method), "an operation cannot return `impl Trait`");
    }
}

#[test]
fn self_in_a_parameter_or_return_type_is_rejected() {
    for method in [
        parse_quote!(
            async fn merge(&self, other: Self);
        ),
        parse_quote!(
            async fn merge(&self) -> Self;
        ),
        parse_quote!(
            async fn merge(&self) -> Result<Self::Item, Missing>;
        ),
        parse_quote!(
            async fn merge(&self, items: Vec<(<Self as Merger>::Item,)>);
        ),
        parse_quote!(
            async fn merge(&self) -> [u8; Self::LEN];
        ),
    ] {
        assert_eq!(
            rejection(method),
            "an operation's types are named outside the trait and cannot use `Self`; use \
             a type parameter of the trait instead"
        );
    }
}

#[test]
fn the_receiver_must_be_shared_self() {
    for method in [
        parse_quote!(
            async fn add();
        ),
        parse_quote!(
            async fn add(a: u8);
        ),
        parse_quote!(
            async fn add(self);
        ),
        parse_quote!(
            async fn add(&mut self);
        ),
        parse_quote!(
            async fn add(self: Arc<Self>);
        ),
    ] {
        assert_eq!(rejection(method), "an operation must take `&self`");
    }
}

#[test]
fn a_generic_or_sync_method_is_rejected() {
    let generic = "an operation cannot have type or const parameters";

    assert_eq!(
        rejection(parse_quote!(
            async fn add<T>(&self, a: T);
        )),
        generic
    );
    assert_eq!(
        rejection(parse_quote!(
            async fn add<const N: usize>(&self);
        )),
        generic
    );
    assert_eq!(
        rejection(parse_quote!(
            fn add(&self);
        )),
        "an operation must be an `async fn`"
    );
}
