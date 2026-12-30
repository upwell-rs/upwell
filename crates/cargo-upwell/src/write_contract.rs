//! The `contract` command.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, IsTerminal as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use cargo_upwell::{
    BuildError, CancellationToken, CommandExitCode, ContractBuildError, ContractRequest,
    DiscoveryRequest, ProbeRequestError, build_contracts, probe_request_exit_code,
};

use upwell_contract::RawContract;

use crate::output::write_export;

/// Writes the contracts of the selected application, or checks the files that are there.
pub(crate) fn run(
    discovery: DiscoveryRequest,
    output: Option<PathBuf>,
    check: bool,
    cancellation: &CancellationToken,
) -> ExitCode {
    match write(discovery, output, check, cancellation) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("cargo upwell contract: {}", failure.message);

            ExitCode::from(failure.exit_code.code())
        }
    }
}

struct Failure {
    message: String,
    exit_code: CommandExitCode,
}

impl Failure {
    fn operational(message: String) -> Self {
        Self {
            message,
            exit_code: CommandExitCode::OperationalFailure,
        }
    }

    fn files(action: &str, directory: &Path, error: &io::Error) -> Self {
        Self::operational(format!(
            "could not {action} the contracts in `{}`: {error}",
            directory.display()
        ))
    }

    fn build(error: &ContractBuildError) -> Self {
        Self {
            message: error.to_string(),
            exit_code: match error {
                ContractBuildError::Build(error) => probe_request_exit_code(error),
                ContractBuildError::Output { .. } => CommandExitCode::OperationalFailure,
                _ => CommandExitCode::ValidationFailure,
            },
        }
    }
}

fn write(
    discovery: DiscoveryRequest,
    output: Option<PathBuf>,
    check: bool,
    cancellation: &CancellationToken,
) -> Result<(), Failure> {
    let compiler_wrapper = std::env::current_exe().map_err(|error| {
        Failure::operational(format!("could not find its own executable: {error}"))
    })?;
    let request = ContractRequest {
        discovery,
        compiler_wrapper,
        show_cargo_output: io::stderr().is_terminal(),
    };
    let result = build_contracts(&request, cancellation).map_err(|error| {
        if !request.show_cargo_output {
            print_cargo_output(&error);
        }

        Failure::build(&error)
    })?;
    let directory = output.unwrap_or_else(|| {
        result
            .target
            .manifest_path
            .with_file_name("upwell")
            .join("contract")
    });
    let files = contract_files(&directory, &result.contracts)?;
    let changes = Changes::find(&directory, files)
        .map_err(|error| Failure::files("read", &directory, &error))?;

    if check {
        return changes.check();
    }

    changes
        .apply()
        .map_err(|error| Failure::files("write", &directory, &error))
}

/// The text of every contract by the path of its file.
fn contract_files(
    directory: &Path,
    contracts: &[RawContract],
) -> Result<BTreeMap<PathBuf, String>, Failure> {
    let mut files = BTreeMap::new();

    for contract in contracts {
        let path = directory
            .join(contract.protocol())
            .join(format!("{}.json", contract.name()));
        let json = contract
            .to_json()
            .map_err(|error| Failure::build(&error.into()))?;

        files.insert(path, json);
    }

    Ok(files)
}

/// What differs between the application and the files.
struct Changes {
    outdated: BTreeMap<PathBuf, String>,
    removed: Vec<PathBuf>,
}

impl Changes {
    fn find(directory: &Path, files: BTreeMap<PathBuf, String>) -> io::Result<Self> {
        let current = read_contracts(directory)?;
        let removed = current
            .keys()
            .filter(|path| !files.contains_key(*path))
            .cloned()
            .collect();
        let outdated = files
            .into_iter()
            .filter(|(path, json)| current.get(path) != Some(json))
            .collect();

        Ok(Self { outdated, removed })
    }

    fn check(&self) -> Result<(), Failure> {
        let paths: Vec<_> = self
            .outdated
            .keys()
            .chain(&self.removed)
            .map(|path| format!("  {}", path.display()))
            .collect();

        if paths.is_empty() {
            return Ok(());
        }

        Err(Failure {
            message: format!(
                "these files do not match the application; run `cargo upwell contract` to update \
                 them:\n{}",
                paths.join("\n")
            ),
            exit_code: CommandExitCode::ValidationFailure,
        })
    }

    fn apply(&self) -> io::Result<()> {
        for (path, json) in &self.outdated {
            if let Some(directory) = path.parent() {
                fs::create_dir_all(directory)?;
            }

            write_export(Some(path), |file| file.write_all(json.as_bytes()))?;
            println!("Wrote {}", path.display());
        }

        for path in &self.removed {
            fs::remove_file(path)?;
            println!("Removed {}", path.display());
        }

        Ok(())
    }
}

/// Reads the contracts in the protocol directories of `directory`. Other files are left alone.
///
/// Git can check the files out with other line endings, so those do not count.
fn read_contracts(directory: &Path) -> io::Result<BTreeMap<PathBuf, String>> {
    let mut contracts = BTreeMap::new();

    for protocol in entries(directory)? {
        if !protocol.is_dir() {
            continue;
        }

        for path in entries(&protocol)? {
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }

            let json = fs::read_to_string(&path)?.replace("\r\n", "\n");

            if RawContract::from_json(&json).is_ok() {
                contracts.insert(path, json);
            }
        }
    }

    Ok(contracts)
}

fn entries(directory: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read_dir(directory) {
        Ok(entries) => entries.map(|entry| Ok(entry?.path())).collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Shows why Cargo failed, when its output was not shown as it ran.
fn print_cargo_output(error: &ContractBuildError) {
    if let ContractBuildError::Build(ProbeRequestError::Build { source, .. }) = error
        && let BuildError::Failed { evidence } = source.as_ref()
    {
        eprint!("{}", String::from_utf8_lossy(&evidence.stderr));
    }
}
