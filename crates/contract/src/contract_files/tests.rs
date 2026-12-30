use super::*;
use crate::test_protocol::contract;

fn files(names: &[&str]) -> ContractFiles {
    let mut files = ContractFiles::default();

    for name in names {
        let json = contract(name, &["read"]).to_json().expect("serializable");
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
    let directory = tempfile::TempDir::new().expect("a temporary directory");
    let directory = directory.path();
    let notes = directory.join("http/notes.json");

    files(&["Orders", "Users"])
        .write(directory, None)
        .expect("writable");
    fs::write(&notes, "{}").expect("writable");

    let paths = files(&["Orders"]).write(directory, None).expect("writable");
    let mut left = entries(&directory.join("http")).expect("readable");

    left.sort();

    assert_eq!(paths, [directory.join("http/Orders.json")]);
    assert_eq!(left, [paths[0].clone(), notes]);
}

#[test]
fn a_file_that_is_right_is_not_touched() {
    let directory = tempfile::TempDir::new().expect("a temporary directory");
    let old = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    let files = files(&["Orders"]);

    let paths = files.write(directory.path(), Some(old)).expect("writable");

    assert_eq!(modified(&paths[0]), old);

    files.write(directory.path(), None).expect("writable");

    assert_eq!(modified(&paths[0]), old);

    fs::write(
        &paths[0],
        files.0[Path::new("http/Orders.json")].replace("read", "write"),
    )
    .expect("writable");
    files.write(directory.path(), Some(old)).expect("writable");

    assert_eq!(
        fs::read_to_string(&paths[0]).ok().as_ref(),
        files.0.get(Path::new("http/Orders.json"))
    );
}

#[test]
fn line_endings_do_not_count() {
    let directory = tempfile::TempDir::new().expect("a temporary directory");
    let files = files(&["Orders"]);
    let paths = files.write(directory.path(), None).expect("writable");
    let json = fs::read_to_string(&paths[0])
        .expect("readable")
        .replace('\n', "\r\n");

    fs::write(&paths[0], &json).expect("writable");
    files.write(directory.path(), None).expect("writable");

    assert_eq!(fs::read_to_string(&paths[0]).expect("readable"), json);
}
