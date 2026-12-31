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
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ContractFiles(BTreeMap<PathBuf, String>);

impl ContractFiles {
    /// Adds `<protocol>/<service>.json`.
    pub(crate) fn add(&mut self, contract: &RawContract, json: String) {
        let path = Path::new(contract.protocol()).join(format!("{}.json", contract.name()));

        self.0.insert(path, json);
    }

    /// Makes `directory` hold these contracts, and returns their paths.
    ///
    /// A file that is already right is not touched, so that nothing built from it is built again.
    /// `modified` is the time that a changed file gets instead of the current one. Files that are
    /// not contracts are left alone.
    pub(crate) fn write(
        &self,
        directory: &Path,
        others: OtherContracts,
        modified: Option<SystemTime>,
    ) -> Result<Vec<PathBuf>, WriteError> {
        let current = read_directory(directory)?;
        let mut paths = Vec::new();

        if others == OtherContracts::Delete {
            self.delete_others(directory, &current)?;
        }

        for (path, json) in &self.0 {
            let path = directory.join(path);

            if current.get(&path) != Some(json) {
                replace(&path, json, modified).map_err(|source| WriteError::file(&path, source))?;
            }

            paths.push(path);
        }

        Ok(paths)
    }

    /// Deletes the contracts of services that are gone.
    ///
    /// This comes before the new files are written. On Windows and macOS a service that only
    /// changes the case of its name keeps its file, which would be deleted afterwards.
    fn delete_others(
        &self,
        directory: &Path,
        current: &BTreeMap<PathBuf, String>,
    ) -> Result<(), WriteError> {
        for path in current.keys() {
            let is_kept = path
                .strip_prefix(directory)
                .is_ok_and(|path| self.0.contains_key(path));

            if is_kept {
                continue;
            }

            unless_missing(fs::remove_file(path))
                .map_err(|source| WriteError::file(path, source))?;
        }

        Ok(())
    }
}

/// What happens to a contract in the directory that is not one of the new ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum OtherContracts {
    Delete,
    Keep,
}

/// The value, or none if the file is missing. Another build can delete a file at any time.
fn unless_missing<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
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
            if path.extension() != Some(OsStr::new("json")) || !path.is_file() {
                continue;
            }

            let bytes = unless_missing(fs::read(&path))
                .map_err(|source| WriteError::file(&path, source))?;
            let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());

            let Some(json) = text.map(|text| text.replace("\r\n", "\n")) else {
                continue;
            };

            if RawContract::from_json(&json).is_ok() {
                contracts.insert(path, json);
            }
        }
    }

    Ok(contracts)
}

fn entries(directory: &Path) -> Result<Vec<PathBuf>, WriteError> {
    let paths: io::Result<Option<Vec<_>>> =
        unless_missing(fs::read_dir(directory)).and_then(|entries| {
            let paths = entries.map(|entries| entries.map(|entry| Ok(entry?.path())).collect());

            paths.transpose()
        });

    paths
        .map(Option::unwrap_or_default)
        .map_err(|source| WriteError::file(directory, source))
}

/// Replaces the file in one step, so that a client that is built meanwhile reads a whole one.
fn replace(path: &Path, json: &str, modified: Option<SystemTime>) -> io::Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", process::id()));

    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }

    let replaced =
        write_file(&temporary, json, modified).and_then(|()| fs::rename(&temporary, path));

    if replaced.is_err() {
        // The first error says what is wrong. Deleting the rest of the file is a best effort.
        let _ = fs::remove_file(&temporary);
    }

    replaced
}

fn write_file(path: &Path, text: &str, modified: Option<SystemTime>) -> io::Result<()> {
    use std::io::Write;

    let mut file = File::create(path)?;

    file.write_all(text.as_bytes())?;

    if let Some(modified) = modified {
        file.set_modified(modified)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests;
