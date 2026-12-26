//! A crate that writes specs, implements them and exposes the clients of its implementations. It
//! declares both spec features and is built by CI with one of them at a time and for
//! `wasm32-unknown-unknown`.

#[cfg(feature = "client")]
use upwell::spec::SpecClient;
use upwell_test_macros::{test_handlers, test_spec};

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

/// The address of the names, which their implementation and its clients share.
pub const NAMES: &str = "stores/names";

/// The names in memory, which exist in the server half alone.
#[cfg(feature = "server")]
pub struct Names;

#[test_handlers(id = NAMES, client = pub NamesClient)]
impl StoreApi<String> for Names {
    async fn put(&self, value: String) -> bool {
        !value.is_empty()
    }
}

/// The counts in memory.
#[cfg(feature = "server")]
pub struct Counts;

#[test_handlers(id = "stores/counts", client = pub CountsClient)]
impl StoreApi<u64> for Counts {
    async fn put(&self, value: u64) -> bool {
        value > 0
    }
}

/// The health of this crate, at the address of its spec.
#[cfg(feature = "server")]
pub struct Health;

#[test_handlers(client = pub HealthClient)]
impl HealthApi for Health {
    async fn check(&self) -> bool {
        true
    }
}

/// The clients of every implementation of this crate over one transport. It compiles without the
/// server half, where the implementations do not exist.
#[cfg(feature = "client")]
pub fn clients<C>(transport: &C) -> (NamesClient<C, &C>, CountsClient<C, &C>, HealthClient<C, &C>) {
    (
        SpecClient::over(transport),
        SpecClient::over(transport),
        SpecClient::over(transport),
    )
}

/// The registered implementations, which are there without the client half.
#[cfg(feature = "server")]
const _: () = {
    const fn healthy<T: HealthApi>() {}
    const fn stores<S: StoreApi<T>, T: Clone + Send + 'static>() {}

    healthy::<Health>();
    stores::<Names, String>();
    stores::<Counts, u64>();
};
