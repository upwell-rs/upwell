//! The contract files in one directory.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::time::SystemTime;

use crate::{RawContract, WriteError};

/// The text of each contract, by the path of its file below any directory.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ContractFiles(BTreeMap<PathBuf, String>);

impl ContractFiles {
    /// Adds `<protocol>/<service>.json`.
    pub(crate) fn add(&mut self, contract: &RawContract, json: String) {
        let path = Path::new(contract.protocol()).join(format!("{}.json", contract.name()));

        self.0.insert(path, json);
    }

    /// Makes `directory` hold exactly these contracts, and returns their paths.
    ///
    /// A file that is already right is not touched, so that nothing built from it is built again.
    /// `modified` is the time that a changed file gets instead of the current one. Files that are
    /// not contracts are left alone.
    pub(crate) fn write(
        &self,
        directory: &Path,
        modified: Option<SystemTime>,
    ) -> Result<Vec<PathBuf>, WriteError> {
        let current = read_directory(directory)?;
        let mut paths = Vec::new();

        for (path, json) in &self.0 {
            let path = directory.join(path);

            if current.get(&path) != Some(json) {
                replace(&path, json, modified).map_err(|source| WriteError::file(&path, source))?;
            }

            paths.push(path);
        }

        let removed = current.keys().filter(|path| !paths.contains(path));

        for path in removed {
            fs::remove_file(path).map_err(|source| WriteError::file(path, source))?;
        }

        Ok(paths)
    }
}

/// Reads the contracts in the protocol directories of `directory`.
///
/// Git can check files out with other line endings, so those do not count.
fn read_directory(directory: &Path) -> Result<BTreeMap<PathBuf, String>, WriteError> {
    let mut contracts = BTreeMap::new();

    for protocol in entries(directory)? {
        if !protocol.is_dir() {
            continue;
        }

        for path in entries(&protocol)? {
            if path.extension() != Some(OsStr::new("json")) {
                continue;
            }

            let json = fs::read_to_string(&path)
                .map_err(|source| WriteError::file(&path, source))?
                .replace("\r\n", "\n");

            if RawContract::from_json(&json).is_ok() {
                contracts.insert(path, json);
            }
        }
    }

    Ok(contracts)
}

fn entries(directory: &Path) -> Result<Vec<PathBuf>, WriteError> {
    let entries = fs::read_dir(directory)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect());

    match entries {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        entries => entries.map_err(|source| WriteError::file(directory, source)),
    }
}

/// Replaces the file in one step, so that a client that is built meanwhile reads a whole one.
fn replace(path: &Path, json: &str, modified: Option<SystemTime>) -> io::Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", process::id()));

    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }

    fs::write(&temporary, json)?;

    if let Some(modified) = modified {
        File::options()
            .write(true)
            .open(&temporary)?
            .set_modified(modified)?;
    }

    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests;
