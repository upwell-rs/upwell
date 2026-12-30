//! Building the contracts of an application from the compiler's output.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::{Path, PathBuf};

use cargo_metadata::Artifact;
use thiserror::Error;
use upwell_contract::{CONTRACT_ENV, ContractError, RawContract, read_contracts};

use crate::build::run_cargo;
use crate::{
    BuildRequest, CancellationToken, DiscoveryRequest, ProbeRequestError, SelectedTarget,
    discover_locked,
};

/// Inputs for building one application's contracts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractRequest {
    /// Selects the application.
    pub discovery: DiscoveryRequest,
    /// Executable that Cargo runs in place of the compiler. It must call [`run_compiler_wrapper`](crate::run_compiler_wrapper).
    pub compiler_wrapper: PathBuf,
    /// Whether Cargo's human-readable output is shown on this process's stderr.
    pub show_cargo_output: bool,
}

/// The contracts of the selected application.
#[derive(Debug)]
pub struct ContractResult {
    /// Selected package and binary identity.
    pub target: SelectedTarget,
    /// One contract for each service, ordered by protocol and name.
    pub contracts: Vec<RawContract>,
}

/// Failure while building contracts.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ContractBuildError {
    /// The application could not be selected or compiled.
    #[error(transparent)]
    Build(#[from] ProbeRequestError),

    /// The compiler's output for a crate could not be read.
    #[error("failed to read the compiler output `{}`: {source}", path.display())]
    Output {
        /// The output file.
        path: PathBuf,
        /// Why it could not be read.
        source: std::io::Error,
    },

    /// A crate of the application has an operation that cannot be described.
    #[error("the operations of `{crate_name}` cannot be described: {source}")]
    Crate {
        /// Crate that has the operation.
        crate_name: String,
        /// What is wrong with it.
        source: ContractError,
    },

    /// Two services of one protocol have the same name, and so the same file.
    #[error("the application has two {protocol} services named `{service}`")]
    DuplicateService {
        /// Protocol of the services.
        protocol: String,
        /// Name that they share.
        service: String,
    },

    /// Parts of one service do not fit together.
    #[error(transparent)]
    Contract(#[from] ContractError),

    /// No crate of the application describes a service.
    #[error("the application describes no services; its protocol crates may not support contracts")]
    NoServices,
}

/// Compiles the selected application and describes the services of its workspace crates.
///
/// The application is never run. Cargo supplies the features, `cfg` flags and environment of a
/// normal build, and reuses the result while nothing changes. A compiler wrapper such as sccache
/// would not recognize this one, so it is turned off.
pub fn build_contracts(
    request: &ContractRequest,
    cancellation: &CancellationToken,
) -> Result<ContractResult, ContractBuildError> {
    let discovery = &request.discovery;
    let (workspace, target, _lock) = discover_locked(discovery, cancellation)?;
    let build = BuildRequest {
        cargo: discovery.cargo.clone(),
        current_dir: discovery.current_dir.clone(),
        target: discovery.target.clone(),
        features: discovery.features.clone(),
        workspace_target_directory: workspace.target_directory,
        selected: target.clone(),
        show_cargo_output: request.show_cargo_output,
    };
    let target_directory = build.workspace_target_directory.join("upwell/contract");
    let mut command = build.command("check", &target_directory);
    let mut outputs = Vec::new();

    command
        .env(CONTRACT_ENV, "1")
        .env("RUSTC_WORKSPACE_WRAPPER", &request.compiler_wrapper)
        .env("RUSTC_WRAPPER", "");

    run_cargo(
        command,
        request.show_cargo_output,
        cancellation,
        |artifact| add_output(&mut outputs, &artifact),
    )
    .map_err(|source| ProbeRequestError::Build {
        target: Box::new(target.clone()),
        source: Box::new(source),
    })?;

    let contracts = collect_contracts(&outputs)?;

    if contracts.is_empty() {
        return Err(ContractBuildError::NoServices);
    }

    Ok(ContractResult { target, contracts })
}

/// Keeps the last output of each crate. Cargo builds a crate a second time when a build script or
/// macro uses it too, and that build comes first.
fn add_output(outputs: &mut Vec<CrateOutput>, artifact: &Artifact) {
    if let Some(output) = CrateOutput::of(artifact) {
        outputs.retain(|other| other.source != output.source);
        outputs.push(output);
    }
}

/// Reads the contracts of every crate and joins the parts of each service.
fn collect_contracts(outputs: &[CrateOutput]) -> Result<Vec<RawContract>, ContractBuildError> {
    let mut contracts: BTreeMap<(String, String), RawContract> = BTreeMap::new();

    for output in outputs {
        for contract in output.contracts()? {
            let key = (contract.protocol().to_owned(), contract.name().to_owned());

            match contracts.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(contract);
                }
                Entry::Occupied(mut entry) => {
                    if entry.get_mut().join(contract)?.is_some() {
                        let (protocol, service) = entry.key().clone();

                        return Err(ContractBuildError::DuplicateService { protocol, service });
                    }
                }
            }
        }
    }

    Ok(contracts.into_values().collect())
}

/// The compiler's output for one workspace crate.
struct CrateOutput {
    source: PathBuf,
    crate_name: String,
    path: PathBuf,
}

impl CrateOutput {
    /// Finds the output beside the metadata that Cargo reports. Crates outside the workspace have
    /// none.
    fn of(artifact: &Artifact) -> Option<Self> {
        let path = artifact
            .filenames
            .iter()
            .find_map(|file| output_path(file.as_std_path()))?;

        path.is_file().then(|| Self {
            source: artifact.target.src_path.clone().into_std_path_buf(),
            crate_name: artifact.target.name.replace('-', "_"),
            path,
        })
    }

    fn contracts(&self) -> Result<Vec<RawContract>, ContractBuildError> {
        let output =
            std::fs::read_to_string(&self.path).map_err(|source| ContractBuildError::Output {
                path: self.path.clone(),
                source,
            })?;

        read_contracts(&output, &self.crate_name).map_err(|source| ContractBuildError::Crate {
            crate_name: self.crate_name.clone(),
            source,
        })
    }
}

/// `libshop-1a2b.rmeta` has its output in `shop-1a2b.mir`.
fn output_path(metadata: &Path) -> Option<PathBuf> {
    let name = metadata
        .file_name()?
        .to_str()?
        .strip_prefix("lib")?
        .strip_suffix(".rmeta")?;

    Some(metadata.with_file_name(format!("{name}.mir")))
}

#[cfg(test)]
mod tests;
