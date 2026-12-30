//! Building the contract of an application from the compiler's output.

use std::path::{Path, PathBuf};

use cargo_metadata::Artifact;
use thiserror::Error;
use upwell_contract::{CONTRACT_ENV, Contract, ContractError, Service, read_services};

use crate::build::run_cargo;
use crate::{
    BuildRequest, CancellationToken, DiscoveryRequest, ProbeRequestError, SelectedTarget,
    discover_locked,
};

/// Inputs for building one application's contract.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractRequest {
    /// Selects the application.
    pub discovery: DiscoveryRequest,
    /// Executable that Cargo runs in place of the compiler. It must call [`run_compiler_wrapper`](crate::run_compiler_wrapper).
    pub compiler_wrapper: PathBuf,
    /// Whether Cargo's human-readable output is shown on this process's stderr.
    pub show_cargo_output: bool,
}

/// The contract of the selected application.
#[derive(Debug)]
pub struct ContractResult {
    /// Selected package and binary identity.
    pub target: SelectedTarget,
    /// The application's operations.
    pub contract: Contract,
}

/// Failure while building a contract.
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

    /// The services do not form a valid contract.
    #[error(transparent)]
    Contract(#[from] ContractError),

    /// No crate of the application describes a service.
    #[error("the application describes no services; its protocol crates may not support contracts")]
    NoServices,
}

/// Compiles the selected application and collects the services of its workspace crates.
///
/// The application is never run. Cargo supplies the features, `cfg` flags and environment of a
/// normal build, and reuses the result while nothing changes. A compiler wrapper such as sccache
/// would not recognize this one, so it is turned off.
pub fn build_contract(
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
        |artifact| outputs.extend(CrateOutput::of(&artifact)),
    )
    .map_err(|source| ProbeRequestError::Build {
        target: Box::new(target.clone()),
        source: Box::new(source),
    })?;

    let services = collect_services(&outputs)?;

    if services.is_empty() {
        return Err(ContractBuildError::NoServices);
    }

    Ok(ContractResult {
        target,
        contract: Contract::new(services)?,
    })
}

/// Reads every service once. Cargo builds a crate twice when a build script or macro uses it too.
fn collect_services(outputs: &[CrateOutput]) -> Result<Vec<Service>, ContractBuildError> {
    let mut services: Vec<Service> = Vec::new();

    for output in outputs {
        for service in output.services()? {
            if !services.contains(&service) {
                services.push(service);
            }
        }
    }

    Ok(services)
}

/// The compiler's output for one workspace crate.
struct CrateOutput {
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
            crate_name: artifact.target.name.replace('-', "_"),
            path,
        })
    }

    fn services(&self) -> Result<Vec<Service>, ContractBuildError> {
        let output =
            std::fs::read_to_string(&self.path).map_err(|source| ContractBuildError::Output {
                path: self.path.clone(),
                source,
            })?;

        read_services(&output, &self.crate_name).map_err(|source| ContractBuildError::Crate {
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
