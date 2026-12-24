//! The body of an operation as an async block that behaves as the body of an `async fn` does.

use proc_macro2::Span;
use syn::{Block, FnArg, Signature, Stmt, Type, parse_quote_spanned};

use super::expectation::binding_attrs;

#[cfg(test)]
mod tests;

/// `body` as the body of the function `sig`, which returns a future of `output`.
///
/// Like an `async fn`, the block owns every parameter of `sig` until `body` ends, also those that
/// `body` does not name, and coerces the final value and every `return` to `output`. The
/// `if let` never matches: its `return` is the first of the block, so it gives the others their
/// type.
///
/// The generated tokens are located at `span`, where a future that is not `Send` is reported.
pub(super) fn async_fn_body(sig: &Signature, output: &Type, body: &Block, span: Span) -> Block {
    let span = Span::mixed_site().located_at(span);
    let params = sig
        .inputs
        .iter()
        .filter_map(|arg| hold_parameter(arg, span));

    parse_quote_spanned! {span=> {
        async move {
            if let ::core::option::Option::Some(__ret) = ::core::option::Option::None::<#output> {
                #[allow(unreachable_code)]
                return __ret;
            }

            #(#params)*
            let __ret: #output = #body;

            #[allow(unreachable_code)]
            __ret
        }
    }}
}

/// `let name = name;` with the lint levels of the parameter, as [`binding_attrs`] gives them. The
/// names have the user's spans, so the lints of such a binding are allowed. `None` for the
/// receiver, a reference.
fn hold_parameter(arg: &FnArg, span: Span) -> Option<Stmt> {
    let FnArg::Typed(arg) = arg else {
        return None;
    };
    let attrs = binding_attrs(&arg.attrs);
    let name = &arg.pat;

    Some(parse_quote_spanned! {span=>
        #[allow(clippy::shadow_same, clippy::used_underscore_binding)]
        #(#attrs)*
        let #name = #name;
    })
}
