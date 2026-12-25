//! Descriptor catalog registrations of generated code.
//!
//! The registration goes through the hidden `upwell::catalog::__submit!`, the macro behind
//! `upwell::catalog::register!`, so the crate that reads the catalog also selects its backend.

use proc_macro2::{Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::{Ident, Path};

use crate::paths::Paths;
use crate::source::descriptor_source;

/// The items that register `descriptor` in the descriptor catalog, or no tokens without the
/// `tooling` feature.
///
/// `subject` is the described type, `name` its bare type name and `descriptor` an expression for
/// a `&'static` reference to its descriptor, whose type names the entry's kind. The entry's
/// contributor is the position of `contributor` in the module the macro expands into, so pass the
/// span of the user's own item that the descriptor comes from: a method, or the type's name.
///
/// Beside the submission stands a constant assertion, spanned at `contributor`, that
/// `upwell::catalog::GENERATED` is `true`. A build that turns this crate's `tooling` on without
/// upwell-di's therefore does not compile.
///
/// The items are server code: a caller whose macro also expands on wasm gates it with
/// [`native_only`](crate::gate::native_only).
pub fn catalog_entry(
    subject: &TokenStream,
    name: &str,
    descriptor: &TokenStream,
    contributor: Span,
    paths: &Paths,
) -> TokenStream {
    if !cfg!(feature = "tooling") {
        return TokenStream::new();
    }

    let submit = paths.core("catalog::__submit");
    let entry = paths.core("catalog::CatalogEntry");
    let type_descriptor = paths.core("TypeDescriptor");
    let contributor_ty = paths.core("catalog::Contributor");
    let assertion = tooling_assertion(contributor, paths);
    let location = descriptor_source(contributor, paths);
    let contributor = quote_spanned! {contributor=>
        #contributor_ty::new(#location, ::core::module_path!())
    };

    quote! {
        #submit! {
            #entry::new(
                #type_descriptor::of::<#subject>(#name),
                #descriptor,
            )
            .contributed_at(#contributor)
        }

        #assertion
    }
}

/// The item that fails the build, at `contributor`, when the catalog says it holds no generated
/// entries.
fn tooling_assertion(contributor: Span, paths: &Paths) -> TokenStream {
    let generated = paths.core("catalog::GENERATED");

    quote_spanned! {contributor=>
        const _: () = ::core::assert!(
            #generated,
            "this macro adds descriptor catalog entries: enable the `tooling` feature of `upwell` \
             or `upwell-app`",
        );
    }
}

/// A descriptor literal that generated code both registers and catalogues.
pub(crate) struct Catalogued {
    /// What the registration holds: the literal, or the constant that names it.
    pub descriptor: TokenStream,
    /// The constant and its catalog entry, or no tokens without the `tooling` feature.
    pub items: TokenStream,
}

impl Catalogued {
    /// Catalogues `literal`, a descriptor of type `descriptor_ty` that describes `subject`, as
    /// [`catalog_entry`] does.
    ///
    /// `subject_name` is the bare type name of the subject, as for [`catalog_entry`]. The literal
    /// is written once, in a constant named `constant` that the registration and the
    /// entry share. Without the `tooling` feature the registration keeps the literal itself.
    pub fn new(
        subject: &TokenStream,
        subject_name: &str,
        contributor: Span,
        constant: &Ident,
        descriptor_ty: &Path,
        literal: TokenStream,
        paths: &Paths,
    ) -> Self {
        let entry = catalog_entry(
            subject,
            subject_name,
            &quote!(&#constant),
            contributor,
            paths,
        );

        if entry.is_empty() {
            return Self {
                descriptor: literal,
                items: entry,
            };
        }

        Self {
            descriptor: quote!(#constant),
            items: quote! {
                const #constant: #descriptor_ty = #literal;

                #entry
            },
        }
    }
}

/// The number of catalog submissions in `expanded`, an expansion rendered as a string.
#[cfg(test)]
pub(crate) fn submissions(expanded: &str) -> usize {
    expanded
        .matches(&quote!(catalog::__submit).to_string())
        .count()
}

#[cfg(test)]
mod tests;
