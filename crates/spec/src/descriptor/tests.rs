use super::{OpDescriptor, SpecDescriptor};
use crate::{Operation, Shape};

static PARENT: SpecDescriptor = SpecDescriptor::new(
    "health",
    "1",
    "Health",
    "rpc",
    "upwell-health",
    "0.1.0",
    &[OpDescriptor::new("check", Shape::Unary)],
    &[],
);

static CHILD: SpecDescriptor = SpecDescriptor::new(
    "ledger",
    "2",
    "Ledger",
    "rpc",
    "upwell-ledger",
    "0.2.0",
    &[
        OpDescriptor::new("record", Shape::Unary),
        OpDescriptor::new("watch", Shape::ServerStreaming),
    ],
    &[&PARENT],
);

#[test]
fn new_keeps_every_field() {
    assert_eq!(CHILD.id, "ledger");
    assert_eq!(CHILD.version, "2");
    assert_eq!(CHILD.name, "Ledger");
    assert_eq!(CHILD.protocol, "rpc");
    assert_eq!(CHILD.crate_name, "upwell-ledger");
    assert_eq!(CHILD.crate_version, "0.2.0");
    assert_eq!(
        CHILD.ops,
        &[
            OpDescriptor::new("record", Shape::Unary),
            OpDescriptor::new("watch", Shape::ServerStreaming),
        ]
    );
    assert_eq!(CHILD.extends.len(), 1);
    assert_eq!(CHILD.extends[0].id, "health");
}

struct RecordTx;
struct Recorded;
struct LedgerError;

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
