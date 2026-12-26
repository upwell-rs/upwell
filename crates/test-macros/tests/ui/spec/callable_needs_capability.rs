use upwell::client::{CodecError, Decodes, Encodes, Transport};
use upwell::spec::CallableWith;
use upwell_test_macros::test_spec;

/// A spec with one operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;
}

/// A transport that carries every value but has no capability.
struct Silent;

impl Transport for Silent {
    type Status = ();
}

impl<T> Encodes<T> for Silent {
    fn encode(&self, _value: T) -> Result<Vec<u8>, CodecError> {
        Ok(Vec::new())
    }
}

impl<T> Decodes<T> for Silent {
    fn decode(&self, _body: Vec<u8>) -> Result<T, CodecError> {
        Err(CodecError::internal("nothing is decoded"))
    }
}

/// Accepts a transport that can carry the operation.
fn carried<C>()
where
    ledger_api::Record: CallableWith<C>,
{
}

fn main() {
    carried::<Silent>();
}
