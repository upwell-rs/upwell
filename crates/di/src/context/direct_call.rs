//! The end of a direct call whose context parameters did not resolve.

use std::error::Error;
use std::iter;

#[cfg(test)]
mod tests;

/// Ends a direct call of `method`, a spec's method whose implementation takes the context
/// parameters `params`, because one of them did not resolve with `error`.
///
/// Generated code calls it: the method returns what the spec says, so it has no other way to say
/// that it cannot run.
///
/// # Panics
///
/// Always. The message holds the method, its context parameters, what to do, and `error` with its
/// sources.
#[cold]
#[track_caller]
pub fn direct_call_failed(method: &str, params: &[&str], error: &(dyn Error + 'static)) -> ! {
    let params = params
        .iter()
        .map(|param| format!("`{param}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let causes = iter::successors(Some(error), |&error| error.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ");

    panic!(
        "`{method}` was called directly, but its context parameters ({params}) did not resolve \
         from the current invocation; call it inside an invocation that provides them, or through \
         a client: {causes}"
    );
}
