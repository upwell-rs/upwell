//! A crate that writes specs and declares both spec features, built by CI with one of them at a
//! time and for `wasm32-unknown-unknown`.

use upwell_test_macros::test_spec;

/// A transaction to record.
pub struct RecordTx;

/// A recorded transaction.
pub struct Recorded;

/// The error of a ledger.
pub struct LedgerError;

/// The health of a service.
#[test_spec]
pub trait HealthApi {
    /// Whether the service answers.
    #[op]
    async fn check(&self) -> bool;
}

/// A ledger.
#[test_spec(extends(HealthApi))]
pub trait LedgerApi: HealthApi {
    /// Records a transaction.
    #[op]
    async fn record(&self, tx: RecordTx) -> Result<Recorded, LedgerError>;
}

/// A store of values of one type.
#[test_spec]
pub trait StoreApi<T: Clone + Send + 'static> {
    /// Stores a value.
    #[op]
    async fn put(&self, value: T) -> bool;
}

/// A store of batches of bytes, all of one size.
#[test_spec(extends(StoreApi<[u8; N]>))]
pub trait BatchApi<const N: usize>: StoreApi<[u8; N]> {
    /// The last batch.
    #[op]
    async fn last(&self) -> [u8; N];
}
