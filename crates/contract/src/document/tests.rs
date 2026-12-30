use super::*;
use crate::{ContractError, TypePath};

fn service(protocol: &str, name: &str, operations: &[&str]) -> Service {
    Service {
        protocol: protocol.to_owned(),
        name: name.to_owned(),
        attributes: Default::default(),
        operations: operations
            .iter()
            .map(|name| Operation {
                name: (*name).to_owned(),
                attributes: Default::default(),
                inputs: Vec::new(),
                output: Output {
                    ty: TypePath::new("::shop::Order"),
                    stream: false,
                },
                errors: vec![
                    ErrorCase {
                        code: Some("404".to_owned()),
                        body: ErrorBody::Type(TypePath::new("::shop::Problem")),
                    },
                    ErrorCase {
                        code: None,
                        body: ErrorBody::Dynamic,
                    },
                ],
            })
            .collect(),
    }
}

#[test]
fn a_contract_reads_back_what_it_wrote() {
    let contract = Contract::new([service("http", "Orders", &["read"])]).expect("valid");
    let json = contract.to_json().expect("serializable");

    assert_eq!(Contract::from_json(&json).expect("readable"), contract);
    assert_eq!(
        json,
        r#"{
  "schema": "1.0.0",
  "services": [
    {
      "protocol": "http",
      "name": "Orders",
      "operations": [
        {
          "name": "read",
          "output": {
            "type": "::shop::Order"
          },
          "errors": [
            {
              "code": "404",
              "body": {
                "type": "::shop::Problem"
              }
            },
            {
              "body": "dynamic"
            }
          ]
        }
      ]
    }
  ]
}
"#
    );
}

#[test]
fn services_have_a_stable_order() {
    let one = [
        service("rpc", "Ledger", &[]),
        service("http", "Users", &[]),
        service("http", "Orders", &[]),
    ];
    let mut other = one.clone();
    other.reverse();

    assert_eq!(
        Contract::new(one).expect("valid"),
        Contract::new(other).expect("valid")
    );
}

#[test]
fn an_operation_name_is_unique_in_its_service() {
    let error = Contract::new([service("http", "Orders", &["read", "read"])])
        .expect_err("the name repeats");

    assert!(matches!(error, ContractError::DuplicateOperation { .. }));
}

#[test]
fn another_major_version_is_refused_before_its_fields_are_read() {
    let error = Contract::from_json(r#"{"schema": "2.0.0", "groups": {}}"#)
        .expect_err("the major version differs");

    assert!(matches!(error, ContractError::IncompatibleSchema { .. }));
}

#[test]
fn a_later_minor_version_is_readable() {
    let json = r#"{"schema": "1.4.0", "services": [], "added": true}"#;

    assert!(Contract::from_json(json).is_ok());
}

#[test]
fn handler_blocks_of_one_service_are_joined() {
    let contract = Contract::new([
        service("http", "Orders", &["read"]),
        service("rpc", "Orders", &["read"]),
        service("http", "Orders", &["write"]),
    ])
    .expect("valid");

    assert_eq!(
        contract.services,
        [
            service("http", "Orders", &["read", "write"]),
            service("rpc", "Orders", &["read"]),
        ]
    );
}
