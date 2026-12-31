use super::*;

use tempfile::TempDir;

use crate::Marker;
use crate::test_protocol;

/// The files and problems of the services in the compiler's output.
fn described(output: &str) -> (Vec<PathBuf>, Vec<String>) {
    let directory = TempDir::new().expect("a temporary directory");
    let Described {
        contracts,
        problems,
    } = Described::read(output, &CompiledCrate::new("app"));
    let paths = contracts
        .write(directory.path(), OtherContracts::Delete, None)
        .expect("writable");
    let paths = paths.iter().map(|path| {
        path.strip_prefix(directory.path())
            .expect("a path in the directory")
            .to_path_buf()
    });

    (
        paths.collect(),
        problems.iter().map(ToString::to_string).collect(),
    )
}

#[test]
fn parts_of_a_service_share_a_file() {
    let output = [
        test_protocol::printed_record("a", &test_protocol::json("Orders", &["read"])),
        test_protocol::printed_record("b", &test_protocol::json("Orders", &["write"])),
        test_protocol::printed_record("c", &test_protocol::json("Users", &["read"])),
    ];

    assert_eq!(
        described(&output.concat()),
        (
            vec!["http/Orders.json".into(), "http/Users.json".into()],
            vec![]
        )
    );
}

#[test]
fn services_with_one_name_are_reported() {
    let other = test_protocol::json("Orders", &["write"]).replace("\"/orders\"", "\"/admin\"");
    let output = [
        test_protocol::printed_record("a", &test_protocol::json("Orders", &["read"])),
        test_protocol::printed_record("b", &other),
        test_protocol::printed_record("c", &test_protocol::json("Users", &["read"])),
        test_protocol::printed_record("d", &test_protocol::json("Users", &["read"])),
        test_protocol::printed_record("e", &test_protocol::json("Admin", &["read"])),
    ];

    assert_eq!(
        described(&output.concat()),
        (
            vec!["http/Admin.json".into()],
            vec![
                "the crate has two http services named `Orders`".to_owned(),
                "the http service `Users` has two operations named `read`".to_owned(),
            ]
        )
    );
}

#[test]
fn a_service_with_a_part_that_cannot_be_described_has_no_file() {
    let marker = Marker::new(["Orders", "read"]);
    let good = test_protocol::printed_record("a", &test_protocol::json("Orders", &["write"]));
    let bad = test_protocol::printed_record("b", &test_protocol::record("Orders", &marker));
    let users = test_protocol::printed_record("c", &test_protocol::json("Users", &["read"]));

    for parts in [[&good, &bad, &users], [&bad, &good, &users]] {
        let output: String = parts.into_iter().map(String::as_str).collect();
        let (files, problems) = described(&output);

        assert_eq!(files, [Path::new("http/Users.json")]);
        assert_eq!(problems.len(), 1, "{problems:?}");
    }
}

#[test]
fn names_that_differ_in_case_are_one_file() {
    let output = [
        test_protocol::printed_record("a", &test_protocol::json("Orders", &["read"])),
        test_protocol::printed_record("b", &test_protocol::json("orders", &["write"])),
    ];

    assert_eq!(
        described(&output.concat()),
        (
            vec![],
            vec!["the crate has two http services named `orders`".to_owned()]
        )
    );
}

#[test]
fn an_unreadable_record_keeps_the_other_files() {
    let read = |output: &str| {
        let described = Described::read(output, &CompiledCrate::new("app"));

        other_contracts(&described.problems)
    };
    let marker = Marker::new(["Orders", "read"]);

    assert_eq!(
        read(&test_protocol::printed_record("a", "{}")),
        OtherContracts::Keep
    );
    assert_eq!(
        read(&test_protocol::printed_record(
            "a",
            &test_protocol::record("Orders", &marker)
        )),
        OtherContracts::Delete
    );
}
