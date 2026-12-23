use super::Operation;
use crate::Shape;

/// A request type that implements no serialization trait.
struct RecordTx;

/// A response type that implements no serialization trait.
struct Recorded;

/// An error type that implements no serialization trait.
struct LedgerError;

/// The marker type of a hand-written `record` operation.
struct Record;

impl Operation for Record {
    const NAME: &'static str = "record";
    const SHAPE: Shape = Shape::Unary;
    type Input = RecordTx;
    type Output = Recorded;
    type Error = LedgerError;
}

fn assert_operation<O: Operation>() {}

#[test]
fn operation_needs_no_serde() {
    assert_operation::<Record>();
    assert_eq!(<Record as Operation>::NAME, "record");
    assert_eq!(<Record as Operation>::SHAPE, Shape::Unary);
}
