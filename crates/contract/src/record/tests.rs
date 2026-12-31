use super::*;
use crate::Marker;
use crate::test_protocol;

fn read(output: &str) -> Vec<Result<RawContract, ContractError>> {
    read_contracts(output, &CompiledCrate::new("app")).collect()
}

#[test]
fn a_record_gets_the_types_of_its_own_module() {
    let marker = Marker::new(["Orders", "read"]);
    let output = format!(
        "{}fn a::{marker}(_1: shop::Order) -> [(); 0] {{\n}}\n\
         {}fn b::{marker}(_1: Order) -> [(); 1] {{\n}}\n",
        test_protocol::printed_record("a", &test_protocol::record("Orders", &marker)),
        test_protocol::printed_record("b", &test_protocol::record("Admin", &marker)),
    );

    let json: Vec<_> = read(&output)
        .into_iter()
        .map(|contract| {
            let contract = contract.expect("the record is readable");

            contract.to_json().expect("serializable")
        })
        .collect();

    assert_eq!(
        json,
        [
            test_protocol::record("Orders", &marker).replace(marker.as_str(), "::shop::Order"),
            test_protocol::record("Admin", &marker).replace(marker.as_str(), "::app::Order"),
        ]
    );
}

#[test]
fn a_service_that_cannot_be_described_does_not_affect_others() {
    let marker = Marker::new(["Orders", "read"]);
    let output = format!(
        "{}fn a::{marker}(_1: impl Sized) -> [(); 0] {{\n}}\n{}{}fn c::{marker}(_1: u8) -> [(); 0] {{\n}}\n",
        test_protocol::printed_record("a", &test_protocol::record("Orders", &marker)),
        test_protocol::printed_record("b", &test_protocol::record("Admin", &marker)),
        test_protocol::printed_record("c", &test_protocol::record("Users", &marker)),
    );

    let contracts = read(&output);
    let problems: Vec<_> = contracts
        .iter()
        .filter_map(|contract| Some(contract.as_ref().err()?.to_string()))
        .collect();

    assert_eq!(
        problems,
        [
            "the service `Orders` has no contract: `impl Sized` has no name that a client could use"
                .to_owned(),
            format!(
                "the service `Admin` has no contract: the compiler printed no type for `{marker}`; \
                 build the app again"
            ),
        ]
    );
    assert!(contracts[2].is_ok());
}

#[test]
fn an_unknown_record_is_an_error() {
    let function = record_function(["Orders"]);
    let empty = format!("fn {function}() -> &'static str {{\n}}\n");

    assert!(matches!(
        read(&test_protocol::printed_record("a", "{}"))[..],
        [Err(ContractError::Json(_))]
    ));
    assert!(matches!(
        read(&empty)[..],
        [Err(ContractError::MissingRecord { .. })]
    ));
}

#[test]
fn a_string_survives_its_debug_form() {
    for text in ["", "a\\n\n\t\r\0", "\"'å\u{301}\u{200b}\\\"", "\u{1b}[0m"] {
        let literal = format!("{text:?}");

        assert_eq!(
            unescape(&literal[1..literal.len() - 1]).as_deref(),
            Some(text)
        );
    }
}
