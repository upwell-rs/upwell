//! Compiles generated records with the real compiler and reads them back.

use std::path::Path;
use std::process::Command;

use quote::quote;
use semver::Version;
use syn::{Type, parse_quote};
use tempfile::TempDir;
use upwell_contract::{
    Contract, ErrorBody, ErrorCase, MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV, Operation, Output,
    Protocol, read_contracts,
};
use upwell_macros_core::Paths;
use upwell_macros_core::contract::ContractRecord;

/// A protocol whose services have a path.
#[derive(Clone, Debug, PartialEq)]
struct Http;

impl Protocol for Http {
    type Service = String;
    type Operation = ();
    type Input = ();
    type Output = ();
    type Error = ();

    const NAME: &'static str = "http";
    const VERSION: Version = Version::new(1, 0, 0);
}

/// Two modules have a block for a type with the same name, and one type has two blocks.
fn app() -> String {
    let orders = block("Orders", "read", &parse_quote!(Vec<Self>));
    let more_orders = block("Orders", "write", &parse_quote!(&str));
    let admin = block("AdminOrders", "read", &parse_quote!(Option<Self>));

    quote! {
        pub mod shop {
            pub struct Orders;
            impl crate::Failure for Orders { type Body = u16; }
            #orders
            #more_orders
        }
        pub mod admin {
            pub struct Orders;
            impl crate::Failure for Orders { type Body = Orders; }
            #admin
        }
        pub trait Failure { type Body; }
    }
    .to_string()
}

fn block(name: &str, operation: &str, output: &Type) -> proc_macro2::TokenStream {
    let paths = Paths::upwell();
    let self_ty = parse_quote!(Orders);
    let path = "/\"orders\"".to_owned();
    let mut record = ContractRecord::<Http>::new(&paths, &self_ty, name, path);
    let output = record.marker(operation, "output", output);
    let body = parse_quote!(<Self as crate::Failure>::Body);
    let body = record.marker(operation, "error", &body);

    record.operation(Operation {
        name: operation.to_owned(),
        attributes: (),
        inputs: Vec::new(),
        output: Output {
            ty: output,
            stream: false,
            attributes: (),
        },
        errors: vec![ErrorCase {
            body: ErrorBody::Type(body),
            attributes: (),
        }],
    });

    record.into_tokens().expect("the record is serializable")
}

/// The part of the `upwell` facade that generated code calls.
fn facade() -> String {
    let scan = include_str!("../../contract/src/scan.rs").replace("//!", "//");

    format!("pub mod __private {{ pub mod contract {{ {scan} }} }}")
}

fn rustc(directory: &Path, crate_name: &str, source: &str, arguments: &[&str]) {
    let compiler = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let file = format!("{crate_name}.rs");
    let (variable, value) = MARKER_COMPILER_ENV;

    std::fs::write(directory.join(&file), source).expect("the source is writable");

    let output = Command::new(compiler)
        .current_dir(directory)
        .env(variable, value)
        .args([file.as_str(), "--edition=2024", "--crate-type=lib"])
        .args(arguments)
        .output()
        .expect("the compiler runs");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn types(service: &Contract<Http>) -> (&str, &str) {
    let operation = &service.operations[0];
    let ErrorBody::Type(body) = &operation.errors[0].body else {
        panic!("the error has a typed body");
    };

    (operation.output.ty.as_str(), body.as_str())
}

#[test]
fn generated_records_name_the_types_of_their_block() {
    let directory = TempDir::new().expect("a temporary directory");
    let mut arguments = vec!["--extern", "upwell=libupwell.rlib", "-oapp.mir"];

    arguments.extend(MARKER_COMPILER_ARGS);
    rustc(directory.path(), "upwell", &facade(), &[]);
    rustc(directory.path(), "app", &app(), &arguments);

    let output = std::fs::read_to_string(directory.path().join("app.mir")).expect("the output");
    let mut services: Vec<Contract<Http>> = read_contracts(&output, "app")
        .expect("readable records")
        .iter()
        .map(|contract| contract.to_json().expect("serializable"))
        .map(|json| Contract::from_json(&json).expect("the protocol's own types"))
        .collect();

    services.sort_by(|left, right| {
        (&left.name, &left.operations[0].name).cmp(&(&right.name, &right.operations[0].name))
    });

    let types: Vec<_> = services.iter().map(types).collect();

    assert_eq!(
        types,
        [
            (
                "::std::option::Option<::app::admin::Orders>",
                "::app::admin::Orders"
            ),
            ("::std::vec::Vec<::app::shop::Orders>", "u16"),
            ("&str", "u16"),
        ]
    );
    assert_eq!(services[0].attributes, "/\"orders\"");
}
