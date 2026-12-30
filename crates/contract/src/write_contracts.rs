//! Writing the contracts of the crate that is being compiled.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, SystemTime};

use crate::compiler_call::CompilerTask;
use crate::contract_files::ContractFiles;
use crate::{ContractError, RawContract, WriteError, read_contracts};

/// The contracts of one crate, after they were written.
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct WrittenContracts {
    /// The files that the crate must include, one for each service.
    pub files: Vec<PathBuf>,
    /// Why other services have no file.
    pub problems: Vec<ContractError>,
}

/// Writes the contracts of the crate that the current process compiles, from a macro in that crate.
///
/// The compiler is run a second time with the same arguments. That run expands every macro, follows
/// every import and applies every `cfg`, so it also sees handlers that come after the macro. It
/// writes nothing that the build uses.
///
/// The files go to `upwell/<protocol>/<service>.json` in the crate's `OUT_DIR`, or beside the
/// compiler's output if the package has no build script. A file of a service that is gone is
/// deleted. `folder` gets the same files, unless the crate comes from a registry or a Git
/// repository. It is relative to the package.
///
/// Nothing is written in an editor, in documentation or in a test build. A build cache such as
/// sccache always compiles the crate, because the cached result of a build has no contracts.
pub fn write_contracts(folder: Option<&Path>) -> Result<WrittenContracts, WriteError> {
    let call = match CompilerTask::current() {
        CompilerTask::Build(call) => call,
        CompilerTask::ListFiles => return prevent_cached_build(),
        CompilerTask::Other => return Ok(WrittenContracts::default()),
    };
    let directory = call.contract_directory();
    let output = call.print_markers(&directory.join("compiler"))?;
    let (contracts, problems) = describe(&output, call.crate_name());
    let files = contracts.write(&directory, Some(before_build()))?;

    if let Some(folder) = folder.filter(|_| !call.is_external()) {
        let package = env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default();

        contracts.write(&Path::new(&package).join(folder), None)?;
    }

    Ok(WrittenContracts { files, problems })
}

/// Gives the crate a file that is never the same, so that a build cache finds no earlier build.
fn prevent_cached_build() -> Result<WrittenContracts, WriteError> {
    let path = env::temp_dir().join("upwell-uncached-build");
    let text = format!("{:?} {}", SystemTime::now(), process::id());

    fs::write(&path, text).map_err(|source| WriteError::file(&path, source))?;

    Ok(WrittenContracts {
        files: vec![path],
        problems: Vec::new(),
    })
}

/// A time before the build started. Cargo builds a crate again if a file that it read is newer than
/// the start of its last build.
fn before_build() -> SystemTime {
    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    SystemTime::now() - DAY
}

/// Reads the contracts in the compiler's output and joins the parts of each service.
fn describe(output: &str, crate_name: &str) -> (ContractFiles, Vec<ContractError>) {
    let mut services: BTreeMap<_, Result<RawContract, ContractError>> = BTreeMap::new();
    let mut files = ContractFiles::default();
    let mut problems = Vec::new();

    for contract in read_contracts(output, crate_name) {
        let contract = match contract {
            Ok(contract) => contract,
            Err(problem) => {
                problems.push(problem);

                continue;
            }
        };
        let key = (contract.protocol().to_owned(), contract.name().to_owned());

        match services.entry(key) {
            Entry::Vacant(entry) => {
                entry.insert(Ok(contract));
            }
            Entry::Occupied(mut entry) => {
                if let Ok(first) = entry.get_mut()
                    && let Err(problem) = join(first, contract)
                {
                    *entry.into_mut() = Err(problem);
                }
            }
        }
    }

    for contract in services.into_values() {
        let file = contract.and_then(|contract| Ok((contract.to_json()?, contract)));

        match file {
            Ok((json, contract)) => files.add(&contract, json),
            Err(problem) => problems.push(problem),
        }
    }

    (files, problems)
}

fn join(first: &mut RawContract, part: RawContract) -> Result<(), ContractError> {
    match first.join(part)? {
        None => Ok(()),
        Some(other) => Err(ContractError::DuplicateService {
            protocol: other.protocol().to_owned(),
            service: other.name().to_owned(),
        }),
    }
}

#[cfg(test)]
mod tests;
