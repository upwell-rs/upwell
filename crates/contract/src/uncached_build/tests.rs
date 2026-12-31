use super::*;

use tempfile::TempDir;

#[test]
fn every_file_is_different() {
    let directory = TempDir::new().expect("a temporary directory");
    let write = || write_new_file(directory.path()).expect("writable");
    let first = write();
    let second = write();

    assert_ne!(first, second);
    assert_ne!(
        fs::read(first).expect("readable"),
        fs::read(second).expect("readable")
    );
}

#[test]
fn only_old_files_are_deleted() {
    let directory = TempDir::new().expect("a temporary directory");
    let new = write_new_file(directory.path()).expect("writable");
    let old = directory.path().join(format!("{PREFIX}old"));
    let other = directory.path().join("other");
    let long_ago = SystemTime::now() - 2 * LIFETIME;

    for path in [&old, &other] {
        File::create(path)
            .and_then(|file| file.set_modified(long_ago))
            .expect("writable");
    }

    delete_old_files(directory.path());

    assert!(new.exists());
    assert!(!old.exists());
    assert!(other.exists());
}
