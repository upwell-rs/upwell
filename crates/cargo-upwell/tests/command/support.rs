//! Helpers shared by the command tests: running the binary under the build lock.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::common::cargo_build_lock;
use crate::common::ledger::LedgerTarget as _;

pub(super) fn run_homeledger<const N: usize>(workspace: &Path, arguments: [&str; N]) -> Output {
    let binary = cargo_upwell_binary();

    run_command(
        "cargo-upwell Homeledger command",
        Command::new(binary)
            .args(arguments)
            .target_ledger(workspace)
            .current_dir(workspace),
    )
}

pub(super) fn run_command(name: &str, command: &mut Command) -> Output {
    let _lock = cargo_build_lock();

    upwell_test_utils::run_command(name, command)
}

pub(super) fn cargo_upwell_binary() -> PathBuf {
    std::env::var_os("NEXTEST_BIN_EXE_cargo-upwell")
        .or_else(|| std::env::var_os("NEXTEST_BIN_EXE_cargo_upwell"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_cargo-upwell")))
}
