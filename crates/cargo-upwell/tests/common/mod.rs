use std::fs::{File, OpenOptions};
use std::path::PathBuf;

use fs2::FileExt as _;

pub fn cargo_build_lock() -> File {
    let workspace = workspace_root();
    let lock_path = workspace.join("target/cargo-upwell-tests.lock");

    std::fs::create_dir_all(lock_path.parent().expect("lock path has a parent"))
        .expect("create cargo-upwell test lock directory");

    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path)
        .expect("open cargo-upwell test lock");

    lock.lock_exclusive()
        .expect("lock cargo-upwell test builds");

    lock
}

pub fn workspace_root() -> PathBuf {
    let current = std::env::current_dir().expect("test working directory is available");

    for directory in current.ancestors() {
        let manifest = directory.join("Cargo.toml");

        if manifest.is_file()
            && std::fs::read_to_string(&manifest)
                .expect("workspace manifest is readable")
                .contains("[workspace]")
        {
            return directory.to_path_buf();
        }
    }

    panic!("cargo-upwell tests run below the repository workspace")
}

/// The ledger fixture application the cargo-upwell tests discover, probe and render.
#[allow(dead_code)]
pub mod ledger {
    use std::path::Path;
    use std::process::Command;

    /// The fixture's manifest, relative to the workspace root.
    pub const MANIFEST: &str = "crates/cargo-upwell/tests/fixtures/ledger/Cargo.toml";
    /// The fixture's package name.
    pub const PACKAGE: &str = "upwell-fixture-ledger";
    /// The fixture's binary name.
    pub const BINARY: &str = "upwell-fixture-ledger";

    /// Points a cargo-upwell invocation at the ledger fixture.
    pub trait LedgerTarget {
        /// Selects the fixture's manifest, package and binary under `workspace`.
        fn target_ledger(&mut self, workspace: &Path) -> &mut Self;
    }

    impl LedgerTarget for Command {
        fn target_ledger(&mut self, workspace: &Path) -> &mut Self {
            self.arg("--manifest-path")
                .arg(workspace.join(MANIFEST))
                .arg("--package")
                .arg(PACKAGE)
                .arg("--bin")
                .arg(BINARY)
        }
    }
}
