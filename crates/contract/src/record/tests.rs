use super::*;
use crate::Marker;
use crate::test_protocol::contract;

fn printed(module: &str, text: &str) -> String {
    let function = record_function(["Orders"]);

    format!(
        "fn {module}::{function}() -> &str {{\n    let mut _0: &str;\n\n    bb0: {{\n        \
         _0 = const {text:?};\n        return;\n    }}\n}}\n"
    )
}

fn record(name: &str, marker: &Marker) -> String {
    contract(name, &["read"])
        .to_json()
        .expect("serializable")
        .replace("::shop::Order", marker.as_str())
}

#[test]
fn a_record_gets_the_types_of_its_own_module() {
    let marker = Marker::new(["Orders", "read"]);
    let output = format!(
        "{}fn a::{marker}(_1: shop::Order) -> [(); 0] {{\n}}\n\
         {}fn b::{marker}(_1: Order) -> [(); 1] {{\n}}\n",
        printed("a", &record("Orders", &marker)),
        printed("b", &record("Admin", &marker)),
    );

    let json = read_contracts(&output, "app").into_iter().map(|contract| {
        let contract = contract.expect("the record is readable");

        contract.to_json().expect("serializable")
    });

    assert_eq!(
        json.collect::<Vec<_>>(),
        [
            record("Orders", &marker).replace(marker.as_str(), "::shop::Order"),
            record("Admin", &marker).replace(marker.as_str(), "::app::Order"),
        ]
    );
}

#[test]
fn a_service_that_cannot_be_described_does_not_affect_others() {
    let marker = Marker::new(["Orders", "read"]);
    let output = format!(
        "{}fn a::{marker}(_1: impl Sized) -> [(); 0] {{\n}}\n{}{}fn c::{marker}(_1: u8) -> [(); 0] {{\n}}\n",
        printed("a", &record("Orders", &marker)),
        printed("b", &record("Admin", &marker)),
        printed("c", &record("Users", &marker)),
    );

    let contracts = read_contracts(&output, "app");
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
    let empty = format!("fn {function}() -> &str {{\n}}\n");

    assert!(matches!(
        read_contracts(&printed("a", "{}"), "app")[..],
        [Err(ContractError::Json(_))]
    ));
    assert!(matches!(
        read_contracts(&empty, "app")[..],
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
