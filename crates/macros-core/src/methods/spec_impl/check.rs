//! The checks that the trait of a trait impl is a spec its protocol can register, and that the
//! methods with context parameters are operations of it.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens as _, format_ident, quote_spanned};
use syn::ext::IdentExt as _;
use syn::{Ident, ImplItem, ItemImpl, LitStr, Path, Type};

use crate::attr::attrs_named;
use crate::paths::Paths;
use crate::source::respan;
use crate::spec::{SERVER_CONST, SPEC_CONST, path_text};

use super::classify::ContextMethod;

#[cfg(test)]
mod tests;

/// The checks of one block, and the name of the spec's descriptor they give the items after them.
pub(super) struct SpecChecks {
    /// A constant with the spec's descriptor. It is the first use of the spec, so a trait that is
    /// no spec is an error there, and everything else reads the descriptor through it.
    pub(super) descriptor: Ident,
    /// The constant and the assertions.
    pub(super) items: TokenStream,
}

/// The checks that `spec`, the trait `subject` implements, is a spec of the protocol `protocol`
/// whose crate has its `server` feature on.
///
/// Every error is reported at the trait's name in `spec`.
pub(super) fn spec_checks(
    spec: &Path,
    subject: &Type,
    protocol: &LitStr,
    paths: &Paths,
) -> SpecChecks {
    let span = trait_span(spec);
    let path = path_text(spec);
    let descriptor = format_ident!("{SPEC_CONST}", span = span);
    let server = format_ident!("{SERVER_CONST}", span = span);
    let descriptor_ty = paths.core("spec::SpecDescriptor");
    let assert_protocol = respan(
        paths
            .core("spec::__private::assert_protocol")
            .into_token_stream(),
        span,
    );
    let disabled =
        format!("enable the `server` feature of the crate that defines the spec `{path}`");
    let items = quote_spanned! {span=>
        const #descriptor: &#descriptor_ty = <#subject as #spec>::#descriptor;
        const _: () = #assert_protocol(#descriptor, #path, #protocol);
        const _: () = ::core::assert!(<#subject as #spec>::#server, #disabled);
    };

    SpecChecks { descriptor, items }
}

/// The checks that every method of `item` that `methods` describes, which are those with context
/// parameters, is an operation of `spec`, whose descriptor is in the constant `descriptor`.
///
/// An error is reported at the method's name. The compiler reports on top that the trait has no call
/// bridge for the method.
pub(super) fn operation_checks(
    spec: &Path,
    descriptor: &Ident,
    item: &ItemImpl,
    methods: &[Option<ContextMethod>],
    paths: &Paths,
) -> TokenStream {
    let path = path_text(spec);
    let assert_operation = paths.core("spec::__private::assert_operation");

    item.items
        .iter()
        .zip(methods)
        .filter_map(|(item, params)| match item {
            ImplItem::Fn(method) => params.as_ref().map(|_| method),
            _ => None,
        })
        .map(|method| {
            let cfgs = attrs_named(&method.attrs, "cfg");
            let ident = &method.sig.ident;
            let name = ident.unraw().to_string();
            let span = Span::call_site().located_at(ident.span());
            let assert_operation = respan(assert_operation.to_token_stream(), span);

            quote_spanned! {span=>
                #(#cfgs)*
                const _: () = #assert_operation(#descriptor, #path, #name);
            }
        })
        .collect()
}

/// The place of the trait's own name in the path `spec`, for tokens of the macro: a lint sees that
/// they are generated.
fn trait_span(spec: &Path) -> Span {
    spec.segments
        .last()
        .map_or_else(Span::call_site, |segment| {
            Span::call_site().located_at(segment.ident.span())
        })
}
