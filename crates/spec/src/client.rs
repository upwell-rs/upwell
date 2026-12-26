//! What every generated client of a spec offers beside its operations.

use std::borrow::Borrow;

#[cfg(test)]
mod tests;

/// The client of a spec, which calls the spec's operations over the transport `C`.
///
/// A `#[spec]` trait `LedgerApi` generates `LedgerApiClient<C, H = C>`, where `H` is what the
/// client holds its transport through, its [`Holder`](Self::Holder). The client's own namespace
/// has only `new`, the operations and the accessors of the extended specs' clients. The rest is
/// here, so an operation may be named `transport` or `over`. It then hides the method of this
/// trait, which is called as `SpecClient::transport(&client)`.
///
/// The client of a generic spec has the parameters of its trait first: `Crud<T>` generates
/// `CrudClient<T, C, H = C>`.
///
/// That client calls the implementation at the spec's own address. The one of an implementation with
/// another address is `LedgerApiClientAt<I, C, H = C>` for a [`SpecInstance`](crate::SpecInstance)
/// `I`, which `client = ..` at the `impl` block gives a name of its own.
///
/// `LedgerApiClient::new(transport)` gives a client that owns its transport.
/// [`over`](Self::over) gives one that shares or borrows it:
///
/// ```ignore
/// use upwell::spec::SpecClient as _;
///
/// let shared = LedgerApiClient::<Http, Arc<Http>>::over(Arc::clone(&transport));
/// let borrowed = LedgerApiClient::<Http, &Http>::over(&transport);
/// ```
///
/// A generated client is `Clone` when its holder is, so a client over an `Arc` is cloned without
/// cloning the transport.
///
/// A client that holds its transport neither as `C` nor as `&C`, such as through an `Arc<C>`, has
/// the operations but not the accessors of the extended specs' clients, since one signature cannot
/// return the borrow of every holder. `Client::<C, &C>::over(client.transport())` has them.
///
/// The trait can be implemented by hand for a client that is not generated. It may gain methods
/// with a default body.
pub trait SpecClient<C>: Sized {
    /// What the client holds its transport through: the transport itself, a `&C`, an `Arc<C>` or
    /// another type that lends a `C`.
    type Holder: Borrow<C>;

    /// A client that calls the operations over the transport `holder` lends.
    fn over(holder: Self::Holder) -> Self;

    /// The transport the operations are called over.
    fn transport(&self) -> &C;
}
