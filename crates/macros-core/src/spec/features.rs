//! The cargo features of the spec crate that select the server and the client half of a spec.
//!
//! The gates are emitted as `#[cfg(feature = "..")]`, so they are evaluated where the spec is
//! written, not in the macro crate. A feature that crate does not declare would silently drop its
//! half, so the expansion also emits a check that turns Cargo's own `unexpected_cfgs` lint into
//! an error, which names the feature to add to `Cargo.toml`. As a lint, the check is silent where
//! lints are capped or the compiler is not told the crate's features; [`expand`](super::expand)
//! lists when.

use proc_macro2::{Span, TokenStream};
use quote::quote_spanned;
use syn::{Attribute, Expr, Ident, LitStr, parse_quote_spanned};

#[cfg(test)]
mod tests;

/// A cargo feature every spec crate declares, and every crate that names the client of an
/// implementation.
#[derive(Clone, Copy)]
pub(crate) enum SpecFeature {
    /// Compiles what an implementation is registered and called through.
    Server,
    /// Compiles the generated client.
    Client,
}

impl SpecFeature {
    /// The feature's name in `Cargo.toml`.
    fn name(self) -> &'static str {
        match self {
            Self::Server => "server",
            Self::Client => "client",
        }
    }

    /// The `#[cfg]` attribute that keeps an item only with this feature.
    ///
    /// `span` is a place in the user's source, such as the trait's name. With the span of the
    /// macro, the compiler would advise about the macro crate instead of the spec crate.
    pub(crate) fn gate(self, span: Span) -> Attribute {
        let name = LitStr::new(self.name(), span);

        parse_quote_spanned!(span=> #[cfg(feature = #name)])
    }

    /// The expression that says whether the spec crate has this feature on. `span` is as for
    /// [`gate`](Self::gate).
    pub(super) fn enabled(self, span: Span) -> Expr {
        let name = LitStr::new(self.name(), span);

        parse_quote_spanned!(span=> ::core::cfg!(feature = #name))
    }
}

/// An item that fails to compile, at the name `ident` in the user's source, for every feature of
/// `features` the crate does not declare. It repeats `cfgs`, the `#[cfg]` attributes of the spec.
pub(crate) fn declaration_check(
    ident: &Ident,
    features: &[SpecFeature],
    cfgs: &[Attribute],
) -> TokenStream {
    let span = ident.span();
    let gates = features.iter().map(|feature| feature.gate(span));

    quote_spanned! {span=>
        #(#cfgs)*
        #[deny(unexpected_cfgs)]
        const _: () = {
            #(
                #gates
                const _: () = ();
            )*
        };
    }
}
