use super::*;
use crate::record_function;
use crate::test_protocol::contract;

/// Prints a record without markers, like a handler block in the module `module`.
fn printed(module: &str, json: &str) -> String {
    let function = record_function([module]);

    format!("fn {function}() -> &str {{\n        _0 = const {json:?};\n}}\n")
}

fn record(name: &str, operations: &[&str]) -> String {
    contract(name, operations).to_json().expect("serializable")
}

fn described(output: &str) -> (Vec<PathBuf>, Vec<String>) {
    let directory = tempfile::TempDir::new().expect("a temporary directory");
    let (files, problems) = describe(output, "app");
    let paths = files.write(directory.path(), None).expect("writable");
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
        printed("a", &record("Orders", &["read"])),
        printed("b", &record("Orders", &["write"])),
        printed("c", &record("Users", &["read"])),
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
    let other = record("Orders", &["write"]).replace("\"/orders\"", "\"/admin\"");
    let output = [
        printed("a", &record("Orders", &["read"])),
        printed("b", &other),
        printed("c", &record("Users", &["read"])),
        printed("d", &record("Users", &["read"])),
        printed("e", &record("Admin", &["read"])),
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
