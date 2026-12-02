//! Finds the `cargo-upwell-renderer-compiler` worker binary that compiles renderer components.

use std::path::{Path, PathBuf};

use super::ComponentRenderError;

const COMPILER_NAME: &str = if cfg!(windows) {
    "cargo-upwell-renderer-compiler.exe"
} else {
    "cargo-upwell-renderer-compiler"
};

/// Returns the compiler worker: the path Cargo gives an integration test, or the first match in
/// the directories searched from the running executable.
pub(super) fn compiler_executable() -> Result<PathBuf, ComponentRenderError> {
    if let Some(path) = std::env::var_os("CARGO_BIN_EXE_cargo-upwell-renderer-compiler") {
        return Ok(path.into());
    }

    let current = std::env::current_exe().map_err(ComponentRenderError::CompilerIo)?;

    search_directories(&current)
        .map(|directory| directory.join(COMPILER_NAME))
        .find(|path| path.is_file())
        .ok_or(ComponentRenderError::CompilerMissing)
}

/// An installed `cargo-upwell` keeps the worker beside it, so only its own directory and the
/// one above are searched.
#[cfg(not(test))]
fn search_directories(current: &Path) -> impl Iterator<Item = &Path> {
    current.ancestors().skip(1).take(2)
}

/// Cargo gives unit-test binaries no `CARGO_BIN_EXE_*` path, and since its build-dir layout it
/// places them in `<profile>/build/<package>/<hash>/out/`, several levels below the profile
/// directory that holds the worker. Tests therefore search every ancestor.
#[cfg(test)]
fn search_directories(current: &Path) -> impl Iterator<Item = &Path> {
    current.ancestors().skip(1)
}
