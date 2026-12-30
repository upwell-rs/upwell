//! Builds a small workspace with Cargo, and reads the contracts that `finish!` wrote.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use semver::Version;
use tempfile::TempDir;
use upwell_contract::{
    Contract, ErrorBody, ErrorCase, Input, Marker, Operation, Output as OperationOutput, Protocol,
    record_function,
};

const WORKSPACE: &str = r#"
    [workspace]
    members = ["app", "mail", "types"]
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
    mail = { path = "../mail" }
    upwell-macros = { path = 'MACROS' }
"#;
/// The macro crate of a protocol. Its handler macro generates markers only for the contracts.
const MAIL_MANIFEST: &str = r#"
    [package]
    name = "mail"
    version = "0.1.0"
    edition = "2024"
    [lib]
    proc-macro = true
"#;
const MAIL: &str = r#"
    use proc_macro::TokenStream;
    #[proc_macro]
    pub fn described(input: TokenStream) -> TokenStream {
        if std::env::var_os("UPWELL_CONTRACT").is_some() { input } else { TokenStream::new() }
    }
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
/// `finish!` comes before the handlers. `RECORD`, `INPUT`, `OUTPUT` and `BODY` are generated names,
/// as a handler macro would write them.
const LIBRARY: &str = r#"
    #![deny(warnings)]
    upwell_macros::finish!(FOLDER);
    mod scan;
    pub mod orders {
        #[cfg(not(feature = "receipts"))] pub use api::Order as Answer;
        #[cfg(feature = "receipts")] pub use api::Receipt as Answer;
        macro_rules! generated { () => { mail::described! {
            fn INPUT() -> (u64, [(); 0]) { loop {} }
            fn OUTPUT() -> (Vec<Answer>, [(); crate::scan::local_paths(
                ::core::any::type_name::<Vec<Answer>>(), ::core::module_path!(),
            )]) { loop {} }
            fn BODY() -> (api::Problem, [(); 0]) { loop {} }
            fn RECORD() -> &'static str { TEXT }
        } } }
        generated!();
    }
"#;
const FOLDER: &str = r#"contract = "../client/contract""#;

/// A protocol that Upwell does not know.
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

/// A workspace with an app, its types and a protocol's macro crate.
struct Shop(TempDir);

impl Shop {
    fn new() -> Self {
        let shop = Self(TempDir::new().expect("a temporary directory"));
        let macros = PathBuf::from(variable("CARGO_MANIFEST_DIR"));
        let scan = fs::read_to_string(macros.join("../contract/src/scan.rs"));
        let scan = scan.expect("the generated code's helper");
        let lock = fs::read_to_string(macros.join("../../Cargo.lock")).expect("the versions");

        shop.write("Cargo.toml", WORKSPACE);
        shop.write("Cargo.lock", &lock);
        shop.write(
            "app/Cargo.toml",
            &APP_MANIFEST.replace("MACROS", &macros.display().to_string()),
        );
        shop.write("app/src/scan.rs", &format!("#![allow(dead_code)]\n{scan}"));
        shop.write("app/src/lib.rs", &library("Orders", ""));
        shop.write("mail/Cargo.toml", MAIL_MANIFEST);
        shop.write("mail/src/lib.rs", MAIL);
        shop.write("types/Cargo.toml", TYPES_MANIFEST);
        shop.write("types/src/lib.rs", TYPES);

        shop
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.path().join(path);

        fs::create_dir_all(path.parent().expect("a parent")).expect("a source directory");
        fs::write(path, text).expect("the source is writable");
    }

    fn cargo(&self, arguments: &[&str]) -> Output {
        Command::new(variable("CARGO"))
            .args(arguments)
            .args(["--package", "shop-app"])
            .env("CARGO_TARGET_DIR", self.0.path().join("target"))
            .current_dir(self.0.path())
            .output()
            .expect("Cargo runs")
    }

    /// Builds the app and returns what Cargo reported.
    fn build(&self, arguments: &[&str]) -> String {
        let output = self.cargo(&[&["build"], arguments].concat());
        let errors = String::from_utf8_lossy(&output.stderr).into_owned();

        assert!(output.status.success(), "{errors}");

        errors
    }

    /// The contracts in every directory of the build.
    fn contracts(&self) -> Vec<PathBuf> {
        let mut contracts = Vec::new();

        find_contracts(&self.0.path().join("target"), &mut contracts);
        contracts.sort();

        contracts
    }

    fn contract(&self) -> PathBuf {
        let mut contracts = self.contracts();

        assert_eq!(contracts.len(), 1, "{contracts:?}");

        contracts.remove(0)
    }
}

/// Reads what the test runner sets, because CI can run the tests in another place than it built
/// them.
fn variable(name: &str) -> OsString {
    std::env::var_os(name).unwrap_or_else(|| panic!("the test runner sets `{name}`"))
}

fn find_contracts(directory: &Path, contracts: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("a readable directory") {
        let path = entry.expect("a readable entry").path();

        if path.is_dir() {
            find_contracts(&path, contracts);
        } else if path.parent().is_some_and(|parent| parent.ends_with("mail"))
            && path
                .extension()
                .is_some_and(|extension| extension == "json")
        {
            contracts.push(path);
        }
    }
}

/// The source of the app, with one service and the arguments of `finish!`.
fn library(service: &str, arguments: &str) -> String {
    let marker = |place| Marker::new([service, "read", place]);
    let output = OperationOutput::new(marker("output"), ());
    let mut operation = Operation::new("read", "inbox".to_owned(), output);

    operation.inputs = vec![Input::new("id", marker("id"), ())];
    operation.errors = vec![ErrorCase::new(ErrorBody::Type(marker("body")), 404)];

    let record = Contract::<Mail, Marker>::new(service, (), vec![operation]);
    let record = record.to_json().expect("the record is serializable");

    LIBRARY
        .replace("FOLDER", arguments)
        .replace("RECORD", &record_function([service]))
        .replace("INPUT", marker("id").as_str())
        .replace("OUTPUT", marker("output").as_str())
        .replace("BODY", marker("body").as_str())
        .replace("TEXT", &format!("{record:?}"))
}

fn read(path: &Path) -> Contract<Mail> {
    let json = fs::read_to_string(path).expect("the contract was written");

    Contract::from_json(&json).expect("the contract is valid")
}

fn output(path: &Path) -> String {
    read(path).operations[0].output.ty.to_string()
}

fn compiles_the_app(report: &str) -> bool {
    report.contains("Compiling shop-app")
}

#[test]
fn a_build_writes_the_contracts() {
    let shop = Shop::new();

    shop.build(&[]);

    let path = shop.contract();
    let operation = &read(&path).operations[0];

    assert!(path.ends_with("mail/Orders.json"));
    assert_eq!(operation.inputs[0].ty.as_str(), "u64");
    assert_eq!(
        operation.output.ty.as_str(),
        "::std::vec::Vec<::shop_types::Order>"
    );
    assert!(matches!(
        &operation.errors[0].body,
        ErrorBody::Type(ty) if ty.as_str() == "::shop_types::Problem"
    ));
    assert!(
        !compiles_the_app(&shop.build(&[])),
        "the written files do not cause another build"
    );

    fs::remove_file(&path).expect("the contract is removable");
    shop.build(&[]);

    assert!(path.exists(), "a deleted file is written again");

    shop.write("app/src/lib.rs", &library("Invoices", ""));
    shop.build(&[]);

    assert!(shop.contract().ends_with("mail/Invoices.json"));

    shop.write(
        "app/src/lib.rs",
        "upwell_macros::finish!(); pub fn broken() -> Missing { loop {} }",
    );

    let failed = shop.cargo(&["build"]);
    let errors = String::from_utf8_lossy(&failed.stderr);

    assert!(errors.contains("cannot find type `Missing`"), "{errors}");
    assert!(
        errors.contains("contracts of this crate were not updated"),
        "{errors}"
    );
    assert!(shop.contract().ends_with("mail/Invoices.json"));
}

#[test]
fn each_configuration_has_its_own_contracts() {
    let shop = Shop::new();

    shop.write("app/build.rs", "fn main() {}");
    shop.build(&[]);

    let path = shop.contract();

    shop.build(&["--features", "receipts"]);

    let receipts: Vec<_> = shop
        .contracts()
        .into_iter()
        .filter(|other| *other != path)
        .collect();

    assert_eq!(output(&path), "::std::vec::Vec<::shop_types::Order>");
    assert_eq!(receipts.len(), 1);
    assert_eq!(
        output(&receipts[0]),
        "::std::vec::Vec<::shop_types::Receipt>"
    );
}

#[test]
fn a_client_crate_gets_its_own_copy() {
    let shop = Shop::new();
    let folder = shop.0.path().join("client/contract/mail");

    shop.write("app/src/lib.rs", &library("Orders", FOLDER));
    shop.build(&[]);

    assert_eq!(
        read(&folder.join("Orders.json")),
        read(&shop.contract()),
        "both files are the same"
    );

    shop.write("app/src/lib.rs", &library("Invoices", FOLDER));
    shop.build(&[]);

    assert!(folder.join("Invoices.json").exists());
    assert!(!folder.join("Orders.json").exists());
}
