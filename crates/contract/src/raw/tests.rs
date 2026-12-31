use super::*;
use crate::test_protocol;
use crate::test_protocol::Http;
use crate::{CompiledCrate, Contract, ResolveError};

fn raw(name: &str, operations: &[&str]) -> RawContract {
    let json = test_protocol::json(name, operations);

    RawContract::from_json(&json).expect("valid")
}

#[test]
fn an_unknown_protocol_is_copied_unchanged() {
    let json = test_protocol::json("Orders", &["read", "write"]);
    let raw = RawContract::from_json(&json).expect("valid");

    assert_eq!((raw.protocol(), raw.name()), ("http", "Orders"));
    assert_eq!(raw.to_json().expect("serializable"), json);
}

#[test]
fn markers_become_the_printed_types() {
    let marker = Marker::new(["Orders", "read", "output"]);
    let output = format!("fn orders::{marker}(_1: extern \"C\" fn(shop::Order)) -> [(); 0] {{\n");
    let types = MarkerTypes::read(&output, &CompiledCrate::new("app"));
    let record = test_protocol::record("Orders", &marker);

    let raw = RawContract::resolve(&record, "orders", &types).expect("the marker has a type");
    let json = raw.to_json().expect("serializable");
    let contract: Contract<Http> = Contract::from_json(&json).expect("readable");

    assert_eq!(
        contract.operations[0].output.ty.as_str(),
        "extern \"C\" fn(::shop::Order)"
    );
    assert!(matches!(
        RawContract::resolve(&record, "admin", &types),
        Err(ContractError::Type(ResolveError::MissingMarker { .. }))
    ));
}

#[test]
fn a_marker_name_inside_a_text_is_kept() {
    for text in [
        "text \"__upwell_type_x\"",
        "\"__upwell_type_x",
        "__upwell_type_x\"",
        "see __upwell_type_x",
    ] {
        let json = test_protocol::json("Orders", &["read"]).replace(
            "\"/orders\"",
            &serde_json::to_string(text).expect("a string"),
        );
        let raw = RawContract::resolve(&json, "orders", &MarkerTypes::default());

        assert_eq!(
            raw.and_then(|raw| raw.to_json()).expect("no marker"),
            json,
            "for `{text}`"
        );
    }
}

#[test]
fn handler_blocks_of_one_service_are_joined() {
    let mut orders = raw("Orders", &["read"]);
    let rest = orders.join(raw("Orders", &["write"])).expect("valid");

    assert!(matches!(rest, Joined::Added));
    assert_eq!(
        orders.to_json().expect("serializable"),
        raw("Orders", &["read", "write"])
            .to_json()
            .expect("serializable")
    );

    let rest = orders.join(raw("Users", &["read"])).expect("valid");

    assert!(matches!(rest, Joined::OtherService(users) if users.name() == "Users"));
}

#[test]
fn an_operation_name_is_unique_in_its_service() {
    let mut orders = raw("Orders", &["read"]);
    let error = orders
        .join(raw("Orders", &["write", "read"]))
        .expect_err("the name repeats");

    assert!(matches!(error, ContractError::DuplicateOperation { .. }));
    assert_eq!(
        orders.to_json().expect("serializable"),
        raw("Orders", &["read"]).to_json().expect("serializable"),
        "a failed join leaves the contract as it was"
    );
}

#[test]
fn attributes_are_compared_by_value() {
    let with_attributes = |attributes: &str| {
        let json = format!(
            r#"{{"schema":"{CONTRACT_SCHEMA_VERSION}","protocol":{{"name":"mail","version":"1.0.0"}},"name":"Orders","attributes":{attributes},"operations":[]}}"#
        );

        RawContract::from_json(&json).expect("valid")
    };
    let cases = [
        (r#"{"a":1,"b":[2]}"#, r#"{ "b": [ 2 ], "a": 1 }"#, true),
        (r#"{"a":1}"#, r#"{"a":2}"#, false),
        (r#"{"a":1}"#, r#"{"b":1}"#, false),
        (r#"{"a":1}"#, r#"{"a":1,"b":1}"#, false),
        ("[1]", "[1,2]", false),
        (
            r#"[{"id":18446744073709551616}]"#,
            r#"[{"id":18446744073709551617}]"#,
            false,
        ),
    ];

    for (first, second, is_same) in cases {
        let rest = with_attributes(first)
            .join(with_attributes(second))
            .expect("valid");

        assert_eq!(
            matches!(rest, Joined::Added),
            is_same,
            "{first} and {second}"
        );
    }
}

#[test]
fn a_name_must_be_a_file_name() {
    for name in ["", "../Orders", "Orders<T>", "Aux", "com1"] {
        let json = test_protocol::json(name, &[]);

        assert!(matches!(
            RawContract::from_json(&json),
            Err(ContractError::InvalidName { .. })
        ));
    }
}
