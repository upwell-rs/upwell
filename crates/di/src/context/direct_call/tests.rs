use super::*;
use crate::context::{ContextError, ScopedError};
use crate::error::Error as DiError;

#[test]
#[should_panic(
    expected = "`Ledger::record` was called directly, but its context parameters (`audit`, `peer`) \
                did not resolve from the current invocation; call it inside an invocation that \
                provides them, or through a client: no invocation context is active"
)]
fn the_message_names_the_method_its_parameters_and_the_way_out() {
    let error = ScopedError::Context(ContextError::OutsideContext);

    direct_call_failed("Ledger::record", &["audit", "peer"], &error);
}

#[test]
#[should_panic(
    expected = "resolving `Audit` in the active invocation failed: missing component: Store"
)]
fn the_message_holds_the_cause_of_a_failed_resolution() {
    let error = ScopedError::Resolution {
        type_name: "Audit",
        source: Box::new(DiError::MissingComponent("Store")),
    };

    direct_call_failed("Ledger::record", &["audit"], &error);
}
