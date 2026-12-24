use quote::{ToTokens as _, quote};
use syn::{TraitItemFn, parse_quote};

use super::*;

#[test]
fn the_block_holds_the_parameters_and_types_every_return() {
    let method: TraitItemFn = parse_quote! {
        async fn add(&self, a: u8, #[allow(unused_variables)] note: String) -> Total { a.into() }
    };
    let body = method.default.expect("the method has a body");
    let block = async_fn_body(&method.sig, &parse_quote!(Total), &body, Span::call_site());

    assert_eq!(
        block.to_token_stream().to_string(),
        quote! {{
            async move {
                if let ::core::option::Option::Some(__ret) = ::core::option::Option::None::<Total> {
                    #[allow(unreachable_code)]
                    return __ret;
                }

                #[allow(clippy::shadow_same, clippy::used_underscore_binding)]
                let a = a;
                #[allow(clippy::shadow_same, clippy::used_underscore_binding)]
                #[allow(unused_variables)]
                let note = note;
                let __ret: Total = { a.into() };

                #[allow(unreachable_code)]
                __ret
            }
        }}
        .to_string()
    );
}
