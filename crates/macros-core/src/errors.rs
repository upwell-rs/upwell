//! Reporting several diagnostics as one.

/// Folds `errors` into one error that reports each of them, in order, or `None` when there is none.
pub(crate) fn combine_errors(errors: impl IntoIterator<Item = syn::Error>) -> Option<syn::Error> {
    errors.into_iter().reduce(|mut combined, error| {
        combined.combine(error);
        combined
    })
}
