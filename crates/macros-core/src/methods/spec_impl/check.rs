//! The checks that the trait of a trait impl is a spec its protocol can register.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens as _, format_ident, quote_spanned};
use syn::{Ident, LitStr, Path, Type};

use crate::paths::Paths;
use crate::source::respan;
use crate::spec::{SERVER_CONST, SPEC_CONST};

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
    let path = spec.to_token_stream().to_string().replace(' ', "");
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

/// The place of the trait's own name in the path `spec`, for tokens of the macro: a lint sees that
/// they are generated.
fn trait_span(spec: &Path) -> Span {
    spec.segments
        .last()
        .map_or_else(Span::call_site, |segment| {
            Span::call_site().located_at(segment.ident.span())
        })
}
