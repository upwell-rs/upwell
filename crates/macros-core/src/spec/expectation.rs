//! The `#[expect(..)]` attributes on the parameters of an operation with a generated body.

use proc_macro2::Span;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned as _;
use syn::{Attribute, FnArg, Meta, Signature, Token, parse_quote_spanned};

#[cfg(test)]
mod tests;

/// The lints that report a parameter its function does not use: the lint and its group.
const UNUSED: [&str; 2] = ["unused_variables", "unused"];

/// The lints of one `#[expect(..)]` on a parameter, by where they are reported. The generated body
/// binds every parameter again as `let name = name;`, so an unused one is reported at that binding.
/// Every other lint is reported at the parameter, and some of them at the binding too.
struct Expectation {
    unused: Vec<Meta>,
    other: Vec<Meta>,
    reason: Option<Meta>,
    span: Span,
}

impl Expectation {
    /// Reads `attr`. `None` when it is no `expect`, or a malformed one, which rustc reports.
    fn parse(attr: &Attribute) -> Option<Self> {
        if !attr.path().is_ident("expect") {
            return None;
        }

        let metas = attr
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .ok()?;
        let (reasons, lints): (Vec<_>, Vec<_>) = metas
            .into_iter()
            .partition(|meta| meta.path().is_ident("reason"));
        let (unused, other) = lints
            .into_iter()
            .partition(|lint| UNUSED.iter().any(|name| lint.path().is_ident(name)));

        Some(Self {
            unused,
            other,
            reason: reasons.into_iter().next(),
            span: Span::mixed_site().located_at(attr.span()),
        })
    }

    /// What stays on the parameter: the lints reported there. `None` when there are none.
    fn on_parameter(&self) -> Option<Attribute> {
        let lints = self.other.iter().chain(&self.reason);

        (!self.other.is_empty()).then(|| parse_quote_spanned!(self.span=> #[expect(#(#lints),*)]))
    }

    /// What the binding carries: an unused parameter is expected there, and the lints that the
    /// parameter already answers for are allowed.
    fn on_binding(&self) -> Vec<Attribute> {
        let unused = self.unused.iter().chain(&self.reason);
        let other = self.other.iter().chain(&self.reason);
        let expect = (!self.unused.is_empty())
            .then(|| parse_quote_spanned!(self.span=> #[expect(#(#unused),*)]));
        let allow = (!self.other.is_empty())
            .then(|| parse_quote_spanned!(self.span=> #[allow(#(#other),*)]));

        expect.into_iter().chain(allow).collect()
    }
}

/// The attributes of the binding of a parameter that has `attrs`, which are lint levels.
pub(super) fn binding_attrs(attrs: &[Attribute]) -> Vec<Attribute> {
    attrs
        .iter()
        .flat_map(|attr| {
            Expectation::parse(attr).map_or_else(
                || vec![attr.clone()],
                |expectation| expectation.on_binding(),
            )
        })
        .collect()
}

/// Removes from the parameters of `sig` the expectations that their bindings now carry.
pub(super) fn strip_moved(sig: &mut Signature) {
    for arg in &mut sig.inputs {
        if let FnArg::Typed(arg) = arg {
            arg.attrs = std::mem::take(&mut arg.attrs)
                .into_iter()
                .filter_map(|attr| match Expectation::parse(&attr) {
                    Some(expectation) => expectation.on_parameter(),
                    None => Some(attr),
                })
                .collect();
        }
    }
}
