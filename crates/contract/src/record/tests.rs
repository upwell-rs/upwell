use super::*;
use crate::test_protocol::contract;
use crate::{Marker, ResolveError};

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
        "{}fn a::{marker}() -> (shop::Order, [(); 0]) {{\n}}\n\
         {}fn b::{marker}() -> (Order, [(); 1]) {{\n}}\n",
        printed("a", &record("Orders", &marker)),
        printed("b", &record("Admin", &marker)),
    );

    let contracts = read_contracts(&output, "app").expect("the records are readable");
    let json = contracts
        .iter()
        .map(|contract| contract.to_json().expect("serializable"));

    assert_eq!(
        json.collect::<Vec<_>>(),
        [
            record("Orders", &marker).replace(marker.as_str(), "::shop::Order"),
            record("Admin", &marker).replace(marker.as_str(), "::app::Order"),
        ]
    );
}

#[test]
fn a_record_without_its_marker_is_an_error() {
    let output = printed("a", &record("Orders", &Marker::new(["Orders"])));

    assert!(matches!(
        read_contracts(&output, "app"),
        Err(ContractError::Type(ResolveError::MissingMarker { .. }))
    ));
}

#[test]
fn an_unknown_record_is_an_error() {
    let function = record_function(["Orders"]);
    let empty = format!("fn {function}() -> &str {{\n}}\n");

    assert!(matches!(
        read_contracts(&printed("a", "{}"), "app"),
        Err(ContractError::Json(_))
    ));
    assert!(matches!(
        read_contracts(&empty, "app"),
        Err(ContractError::MissingRecord { .. })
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
