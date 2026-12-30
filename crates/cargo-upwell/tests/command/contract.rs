//! `cargo upwell contract` against a small workspace without dependencies.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use semver::Version;
use tempfile::TempDir;
use upwell_contract::{
    Contract, ErrorBody, ErrorCase, Input, Marker, Operation, Output as OperationOutput, Protocol,
    record_function,
};

use crate::common::workspace_root;
use crate::support::{cargo_upwell_binary, run_command};

const WORKSPACE: &str = r#"
    [workspace]
    members = ["app", "types"]
    resolver = "3"
"#;
const APP_MANIFEST: &str = r#"
    [package]
    name = "shop-app"
    version = "0.1.0"
    edition = "2024"
    [features]
    receipts = []
    [dependencies]
    api = { path = "../types", package = "shop-types" }
"#;
const TYPES_MANIFEST: &str = r#"
    [package]
    name = "shop-types"
    version = "0.1.0"
    edition = "2024"
"#;
const TYPES: &str = "
    mod model { pub struct Order; pub struct Receipt; pub struct Problem; }
    pub use model::*;
";
/// The library holds the handlers. `RECORD`, `INPUT`, `OUTPUT` and `BODY` are generated names, as a
/// handler macro would write them.
const LIBRARY: &str = r#"
    #![deny(warnings)]
    mod scan;
    mod orders {
        #[cfg(not(feature = "receipts"))] use api::Order as Answer;
        #[cfg(feature = "receipts")] use api::Receipt as Answer;
        macro_rules! ty { ($name:ident, $ty:ty) => {
            #[allow(dead_code, non_snake_case)]
            fn $name() -> ($ty, [(); crate::scan::local_paths(
                ::core::any::type_name::<$ty>(), ::core::module_path!(),
            )]) { loop {} }
        } }
        macro_rules! generated { () => {
            ty!(INPUT, u64);
            ty!(OUTPUT, Vec<Answer>);
            ty!(BODY, api::Problem);
            #[allow(dead_code, non_snake_case)]
            fn RECORD() -> &'static str { TEXT }
        } }
        GENERATED
    }
"#;

/// A protocol that `cargo-upwell` does not know.
#[derive(Clone, Debug, PartialEq)]
struct Mail;

impl Protocol for Mail {
    type Service = ();
    type Operation = String;
    type Input = ();
    type Output = ();
    type Error = u16;

    const NAME: &'static str = "mail";
    const VERSION: Version = Version::new(0, 3, 0);
}

struct Shop(TempDir);

impl Shop {
    fn new() -> Self {
        let shop = Self(TempDir::new().expect("a temporary directory"));
        let scan = workspace_root().join("crates/contract/src/scan.rs");
        let scan = std::fs::read_to_string(scan).expect("the generated code's helper");

        shop.write("Cargo.toml", WORKSPACE);
        shop.write("app/Cargo.toml", APP_MANIFEST);
        shop.write("app/src/main.rs", "fn main() {}");
        shop.write("app/src/scan.rs", &format!("#![allow(dead_code)]\n{scan}"));
        shop.write("app/src/lib.rs", &library("generated!();"));
        shop.write("types/Cargo.toml", TYPES_MANIFEST);
        shop.write("types/src/lib.rs", TYPES);

        shop
    }

    fn path(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.path(path);

        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a source directory");
        std::fs::write(path, text).expect("the source is writable");
    }

    fn contract(&self, arguments: &[&str]) -> Output {
        run_command(
            "cargo upwell contract",
            Command::new(cargo_upwell_binary())
                .args(["upwell", "contract", "--bin", "shop-app"])
                .args(arguments)
                .env("CARGO_TARGET_DIR", self.path("target"))
                .env("CARGO_NET_OFFLINE", "true")
                .current_dir(self.0.path()),
        )
    }
}

fn library(generated: &str) -> String {
    let marker = |place: &str| Marker::new(["orders", place]);
    let read = Operation {
        name: "read".to_owned(),
        attributes: "/orders/{id}".to_owned(),
        inputs: vec![Input {
            name: "id".to_owned(),
            ty: marker("input"),
            stream: false,
            attributes: (),
        }],
        output: OperationOutput {
            ty: marker("output"),
            stream: false,
            attributes: (),
        },
        errors: vec![ErrorCase {
            body: ErrorBody::Type(marker("body")),
            attributes: 404,
        }],
    };
    let record = Contract::<Mail, _>::new("Orders", (), vec![read])
        .to_json()
        .expect("the record is serializable");

    LIBRARY
        .replace("GENERATED", generated)
        .replace("RECORD", &record_function(["orders"]))
        .replace("INPUT", marker("input").as_str())
        .replace("OUTPUT", marker("output").as_str())
        .replace("BODY", marker("body").as_str())
        .replace("TEXT", &format!("{record:?}"))
}

fn read(path: &Path) -> Contract<Mail> {
    let json = std::fs::read_to_string(path).expect("the contract was written");

    Contract::from_json(&json).expect("the contract is valid")
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_contract_is_written_and_checked() {
    let shop = Shop::new();
    let path = shop.path("app/upwell/contract/mail/Orders.json");

    assert_eq!(shop.contract(&["--check"]).status.code(), Some(1));
    assert!(!path.exists(), "a check writes nothing");

    assert_success(&shop.contract(&[]));

    let contract = read(&path);
    let operation = &contract.operations[0];

    assert_eq!(operation.inputs[0].ty.as_str(), "u64");
    assert_eq!(
        operation.output.ty.as_str(),
        "::std::vec::Vec<::shop_types::Order>"
    );
    assert!(matches!(
        &operation.errors[0].body,
        ErrorBody::Type(ty) if ty.as_str() == "::shop_types::Problem"
    ));

    assert_success(&shop.contract(&["--check"]));

    let output = shop.contract(&["--check", "--features", "receipts"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Orders.json"));
}

#[test]
fn features_decide_the_types() {
    let shop = Shop::new();

    assert_success(&shop.contract(&["--features", "receipts", "--output", "contracts"]));

    let contract = read(&shop.path("contracts/mail/Orders.json"));

    assert_eq!(
        contract.operations[0].output.ty.as_str(),
        "::std::vec::Vec<::shop_types::Receipt>"
    );
}

#[test]
fn a_compile_error_is_shown() {
    let shop = Shop::new();

    shop.write("app/src/lib.rs", "pub fn broken() -> Missing { loop {} }");

    let output = shop.contract(&[]);

    assert_eq!(output.status.code(), Some(4));
    let errors = String::from_utf8_lossy(&output.stderr);

    assert!(errors.contains("cannot find type `Missing`"), "{errors}");
}

#[test]
fn an_app_without_services_has_no_contract() {
    let shop = Shop::new();

    shop.write("app/src/lib.rs", "");

    let output = shop.contract(&[]);

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no services"));
}

#[test]
fn only_contracts_of_missing_services_are_removed() {
    let shop = Shop::new();
    let orders = shop.path("app/upwell/contract/mail/Orders.json");
    let users = "app/upwell/contract/mail/Users.json";
    let other = "app/upwell/contract/mail/notes.json";

    assert_success(&shop.contract(&[]));

    let json = std::fs::read_to_string(&orders).expect("the contract was written");

    shop.write(users, &json.replace("Orders", "Users"));
    shop.write(other, "{}");

    assert_eq!(shop.contract(&["--check"]).status.code(), Some(1));
    assert!(shop.path(users).exists(), "a check removes nothing");

    assert_success(&shop.contract(&[]));

    assert!(orders.exists());
    assert!(!shop.path(users).exists());
    assert!(shop.path(other).exists());
}
