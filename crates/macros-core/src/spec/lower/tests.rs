use quote::quote;

use super::*;

/// The error of lowering `method`.
fn rejection(method: TraitItemFn) -> String {
    let mut method = method;

    lower_method(&mut method)
        .expect_err("the method is no operation")
        .to_string()
}

#[test]
fn a_required_operation_returns_a_send_future() {
    let mut method = parse_quote! {
        #[doc = " Records it."]
        async fn record(&self, tx: RecordTx, note: &str) -> Result<Recorded, LedgerError>;
    };
    let params = lower_method(&mut method).expect("the method is an operation");

    assert_eq!(params, ["tx", "note"]);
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
    let mut method = parse_quote! {
        async fn ping(&self) { self.touch().await; }
    };

    lower_method(&mut method).expect("the method is an operation");

    assert_eq!(
        method.to_token_stream().to_string(),
        quote! {
            fn ping(&self) -> impl ::core::future::Future<Output = ()> + ::core::marker::Send {
                async move { self.touch().await; }
            }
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
