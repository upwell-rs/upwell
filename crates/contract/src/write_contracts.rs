//! Writing the contracts of the crate that is being compiled.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::env;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::compiler_call::{CompilerCall, CompilerTask};
use crate::contract_files::{ContractFiles, OtherContracts};
use crate::{
    CompiledCrate, ContractError, Joined, RawContract, WriteError, record, uncached_build,
};

/// The contracts of one crate, after they were written.
#[derive(Debug, Default)]
#[must_use]
#[non_exhaustive]
pub struct WrittenContracts {
    /// The files that the crate must include, so that it is built again when one changes.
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
/// repository. It is relative to the package. A changed file there is newer than every build of the
/// client, which is then built again. It is also newer than this build, so Cargo compiles the crate
/// once more the next time.
///
/// Nothing is written in an editor, in documentation or in a test build. A build cache such as
/// sccache always compiles the crate, because the cached result of a build has no contracts.
pub fn write_contracts(folder: Option<&Path>) -> Result<WrittenContracts, WriteError> {
    let call = match CompilerTask::current()? {
        CompilerTask::Build(call) => call,
        CompilerTask::ListFiles => {
            return Ok(WrittenContracts {
                files: vec![uncached_build::changing_file()?],
                problems: Vec::new(),
            });
        }
        CompilerTask::Other => return Ok(WrittenContracts::default()),
    };
    let directory = call.contract_directory()?;
    let output = call.print_markers(&directory.join("compiler"))?;
    let Described {
        contracts,
        problems,
    } = Described::read(&output, &call.compiled_crate());
    let others = other_contracts(&problems);
    let mut files = contracts.write(&directory, others, Some(before_build()))?;

    if let Some(folder) = client_folder(&call, folder)? {
        files.extend(contracts.write(&folder, others, None)?);
    }

    Ok(WrittenContracts { files, problems })
}

/// The folder in the package, if the crate can write there.
fn client_folder(
    call: &CompilerCall,
    folder: Option<&Path>,
) -> Result<Option<PathBuf>, WriteError> {
    let Some(folder) = folder else {
        return Ok(None);
    };
    let package = env::var_os("CARGO_MANIFEST_DIR").ok_or_else(|| WriteError::UnknownPackage {
        folder: folder.to_path_buf(),
    })?;
    let package = Path::new(&package);

    Ok((!call.is_external(package)).then(|| package.join(folder)))
}

/// Keeps the other files when a record cannot be read, because one can belong to that service.
fn other_contracts(problems: &[ContractError]) -> OtherContracts {
    let has_unknown_service = problems.iter().any(|problem| {
        !matches!(
            problem,
            ContractError::Service { .. }
                | ContractError::DuplicateService { .. }
                | ContractError::DuplicateOperation { .. }
        )
    });

    if has_unknown_service {
        OtherContracts::Keep
    } else {
        OtherContracts::Delete
    }
}

/// A time before the build started. Cargo builds a crate again if a file that it read is newer than
/// the start of its last build.
fn before_build() -> SystemTime {
    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    SystemTime::now() - DAY
}

/// The contracts in the compiler's output, with the parts of each service joined.
#[derive(Debug, Default)]
struct Described {
    contracts: ContractFiles,
    problems: Vec<ContractError>,
}

impl Described {
    fn read(output: &str, compiled: &CompiledCrate) -> Self {
        let mut services: BTreeMap<_, Result<RawContract, ContractError>> = BTreeMap::new();
        let mut described = Self::default();

        for contract in record::read_contracts(output, compiled) {
            let Some(key) = ServiceKey::of(&contract) else {
                described.problems.extend(contract.err());

                continue;
            };

            match services.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(contract);
                }
                Entry::Occupied(mut entry) => {
                    if let Err(problem) = join(entry.get_mut(), contract) {
                        *entry.get_mut() = Err(problem);
                    }
                }
            }
        }

        for contract in services.into_values() {
            let file = contract.and_then(|contract| Ok((contract.to_json()?, contract)));

            match file {
                Ok((json, contract)) => described.contracts.add(&contract, json),
                Err(problem) => described.problems.push(problem),
            }
        }

        described
    }
}

/// What two parts of one service share.
///
/// Names that differ only in case count as one, because they are one file on Windows and macOS.
#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct ServiceKey {
    protocol: String,
    name: String,
}

impl ServiceKey {
    /// The service of a contract, or of the problem that it has.
    fn of(contract: &Result<RawContract, ContractError>) -> Option<Self> {
        let (protocol, name) = match contract {
            Ok(contract) => (contract.protocol(), contract.name()),
            Err(ContractError::Service {
                protocol, service, ..
            }) => (protocol.as_str(), service.as_str()),
            Err(_) => return None,
        };

        Some(Self {
            protocol: protocol.to_ascii_lowercase(),
            name: name.to_ascii_lowercase(),
        })
    }
}

/// Adds a part to a service. A service with a part that cannot be described has no contract,
/// because a client would not notice what is missing.
fn join(
    service: &mut Result<RawContract, ContractError>,
    part: Result<RawContract, ContractError>,
) -> Result<(), ContractError> {
    let Ok(service) = service else {
        return Ok(());
    };

    match service.join(part?)? {
        Joined::Added => Ok(()),
        Joined::OtherService(other) => Err(ContractError::DuplicateService {
            protocol: other.protocol().to_owned(),
            service: other.name().to_owned(),
        }),
    }
}

#[cfg(test)]
mod tests;
