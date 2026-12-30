use super::*;
use crate::{Operation, Output};

fn record() -> (Marker, Service<Marker>) {
    let marker = Marker::new(["Orders", "read"]);
    let service = Service {
        protocol: "http".to_owned(),
        name: "Orders".to_owned(),
        attributes: [("path".to_owned(), "/\"å\"\n".into())].into(),
        operations: vec![Operation {
            name: "read".to_owned(),
            attributes: Default::default(),
            inputs: Vec::new(),
            output: Output {
                ty: marker.clone(),
                stream: true,
            },
            errors: Vec::new(),
        }],
    };

    (marker, service)
}

fn printed(text: &str) -> String {
    let function = record_function(["Orders"]);

    format!(
        "fn orders::{function}() -> &str {{\n    let mut _0: &str;\n\n    bb0: {{\n        \
         _0 = const {text:?};\n        return;\n    }}\n}}\n"
    )
}

#[test]
fn a_record_gets_the_types_of_its_markers() {
    let (marker, service) = record();
    let output = format!(
        "{}\nfn orders::{marker}() -> (shop::Order, [(); 0]) {{\n}}\n",
        printed(&service.to_record().expect("serializable"))
    );

    let services = read_services(&output, "app").expect("the record is readable");

    assert_eq!(services.len(), 1);
    assert_eq!(services[0].attributes, service.attributes);
    assert_eq!(
        services[0].operations[0].output.ty.as_str(),
        "::shop::Order"
    );
    assert!(services[0].operations[0].output.stream);
}

#[test]
fn a_record_without_its_marker_is_an_error() {
    let (_, service) = record();
    let output = printed(&service.to_record().expect("serializable"));

    assert!(matches!(
        read_services(&output, "app"),
        Err(ContractError::Type(_))
    ));
}

#[test]
fn an_unknown_record_is_an_error() {
    assert!(matches!(
        read_services(&printed("{}"), "app"),
        Err(ContractError::Record { .. })
    ));

    let function = record_function(["Orders"]);

    assert!(matches!(
        read_services(&format!("fn {function}() -> &str {{\n}}\n"), "app"),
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
