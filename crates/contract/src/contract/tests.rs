use super::*;
use crate::test_protocol;
use crate::test_protocol::{Http, Source};

#[test]
fn a_contract_reads_back_what_it_wrote() {
    let contract = test_protocol::contract("Orders", &["read"]);
    let json = contract.to_json().expect("serializable");

    assert_eq!(Contract::from_json(&json).expect("readable"), contract);
    assert_eq!(
        json,
        r#"{
  "schema": "1.0.0",
  "protocol": {
    "name": "http",
    "version": "2.1.0"
  },
  "name": "Orders",
  "attributes": {
    "path": "/orders"
  },
  "operations": [
    {
      "name": "read",
      "attributes": {
        "method": "GET",
        "path": "/{id}"
      },
      "inputs": [
        {
          "name": "id",
          "type": "u64",
          "attributes": "path"
        }
      ],
      "output": {
        "type": "::shop::Order",
        "attributes": null
      },
      "errors": [
        {
          "body": {
            "type": "::shop::Problem"
          },
          "attributes": 404
        },
        {
          "body": "dynamic",
          "attributes": 500
        }
      ]
    }
  ]
}
"#
    );
}

#[test]
fn a_protocol_reads_its_own_types() {
    let json = test_protocol::json("Orders", &["read"]);
    let unknown_source = json.replace(r#""attributes": "path""#, r#""attributes": "cookie""#);
    let contract: Contract<Http> = Contract::from_json(&json).expect("readable");

    assert_eq!(contract.operations[0].inputs[0].attributes, Source::Path);
    assert!(matches!(
        Contract::<Http>::from_json(&unknown_source),
        Err(ContractError::Json(_))
    ));
}

#[test]
fn versions_are_checked_before_the_fields_are_read() {
    let read = Contract::<Http>::from_json;

    assert!(matches!(
        read(r#"{"schema": "2.0.0", "groups": {}}"#),
        Err(ContractError::IncompatibleSchema { .. })
    ));
    assert!(matches!(
        read(r#"{"schema": "1.0.0", "protocol": {"name": "rpc", "version": "2.0.0"}}"#),
        Err(ContractError::OtherProtocol { .. })
    ));
    assert!(matches!(
        read(r#"{"schema": "1.0.0", "protocol": {"name": "http", "version": "3.0.0"}}"#),
        Err(ContractError::IncompatibleProtocol { .. })
    ));
}

#[test]
fn a_later_minor_version_is_readable() {
    let json = test_protocol::json("Orders", &["read"])
        .replace(
            r#""schema": "1.0.0","#,
            r#""schema": "1.4.0", "added": true,"#,
        )
        .replace(r#""version": "2.1.0""#, r#""version": "2.7.0""#);

    assert!(Contract::<Http>::from_json(&json).is_ok());
}

#[test]
fn a_file_with_a_repeated_operation_is_not_a_contract() {
    let json = test_protocol::json("Orders", &["read", "read"]);

    assert!(matches!(
        Contract::<Http>::from_json(&json),
        Err(ContractError::DuplicateOperation { .. })
    ));
}
