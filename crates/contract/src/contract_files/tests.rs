use super::*;

use std::time::Duration;

use tempfile::TempDir;

use crate::test_protocol;

fn files(names: &[&str]) -> ContractFiles {
    let mut files = ContractFiles::default();

    for name in names {
        let json = test_protocol::json(name, &["read"]);
        let contract = RawContract::from_json(&json).expect("a contract");

        files.add(&contract, json);
    }

    files
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .expect("the file has a time")
}

#[test]
fn only_contracts_of_missing_services_are_removed() {
    let directory = TempDir::new().expect("a temporary directory");
    let directory = directory.path();
    let notes = directory.join("http/notes.json");

    files(&["Orders", "Users"])
        .write(directory, OtherContracts::Delete, None)
        .expect("writable");
    fs::write(&notes, "{}").expect("writable");

    let paths = files(&["Orders"])
        .write(directory, OtherContracts::Delete, None)
        .expect("writable");
    let mut left = entries(&directory.join("http")).expect("readable");

    left.sort();

    assert_eq!(paths, [directory.join("http/Orders.json")]);
    assert_eq!(left, [paths[0].as_path(), notes.as_path()]);
}

#[test]
fn a_file_that_is_right_is_not_touched() {
    let directory = TempDir::new().expect("a temporary directory");
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let files = files(&["Orders"]);

    let paths = files
        .write(directory.path(), OtherContracts::Delete, Some(old))
        .expect("writable");

    assert_eq!(modified(&paths[0]), old);

    files
        .write(directory.path(), OtherContracts::Delete, None)
        .expect("writable");

    assert_eq!(modified(&paths[0]), old);

    fs::write(
        &paths[0],
        files.0[Path::new("http/Orders.json")].replace("read", "write"),
    )
    .expect("writable");
    files
        .write(directory.path(), OtherContracts::Delete, Some(old))
        .expect("writable");

    assert_eq!(
        fs::read_to_string(&paths[0]).ok().as_ref(),
        files.0.get(Path::new("http/Orders.json"))
    );
}

#[test]
fn line_endings_do_not_count() {
    let directory = TempDir::new().expect("a temporary directory");
    let files = files(&["Orders"]);
    let paths = files
        .write(directory.path(), OtherContracts::Delete, None)
        .expect("writable");
    let json = fs::read_to_string(&paths[0])
        .expect("readable")
        .replace('\n', "\r\n");

    fs::write(&paths[0], &json).expect("writable");
    files
        .write(directory.path(), OtherContracts::Delete, None)
        .expect("writable");

    assert_eq!(fs::read_to_string(&paths[0]).expect("readable"), json);
}

#[test]
fn other_contracts_can_be_kept() {
    let directory = TempDir::new().expect("a temporary directory");
    let write = |names: &[&str]| {
        files(names)
            .write(directory.path(), OtherContracts::Keep, None)
            .expect("writable")
    };
    let orders = write(&["Orders"]);

    write(&["Users"]);

    assert!(orders[0].exists());
}

#[test]
fn files_in_another_form_are_left_alone() {
    let directory = TempDir::new().expect("a temporary directory");
    let assets = directory.path().join("assets");
    let image = assets.join("image.json");

    fs::create_dir_all(assets.join("folder.json")).expect("writable");
    fs::write(&image, [0xff, 0xfe]).expect("writable");
    files(&["Orders"])
        .write(directory.path(), OtherContracts::Delete, None)
        .expect("writable");

    assert!(image.exists());
}

#[test]
fn a_file_that_cannot_be_replaced_leaves_no_other_file() {
    let directory = TempDir::new().expect("a temporary directory");
    let protocol = directory.path().join("http");

    fs::create_dir_all(protocol.join("Orders.json")).expect("writable");

    let written = files(&["Orders"]).write(directory.path(), OtherContracts::Delete, None);

    assert!(matches!(written, Err(WriteError::File { .. })));
    assert_eq!(
        entries(&protocol).expect("readable"),
        [protocol.join("Orders.json")]
    );
}
