//! The `contract` command.

use std::io::{self, IsTerminal as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use cargo_upwell::{
    BuildError, CancellationToken, CommandExitCode, ContractBuildError, ContractRequest,
    DiscoveryRequest, ProbeRequestError, build_contract, probe_request_exit_code,
};

use crate::output::write_export;

/// Writes the contract of the selected application, or checks the file that is there.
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
    let result = build_contract(&request, cancellation).map_err(|error| {
        if !request.show_cargo_output {
            print_cargo_output(&error);
        }

        Failure::build(&error)
    })?;
    let json = result
        .contract
        .to_json()
        .map_err(|error| Failure::build(&error.into()))?;
    let path = output.unwrap_or_else(|| {
        result
            .target
            .manifest_path
            .with_file_name("upwell")
            .join("contract.json")
    });

    if check {
        return check_file(&path, &json);
    }

    write_file(&path, &json).map_err(|error| {
        Failure::operational(format!("could not write `{}`: {error}", path.display()))
    })?;
    println!("Wrote {}", path.display());

    Ok(())
}

/// Shows why Cargo failed, when its output was not shown as it ran.
fn print_cargo_output(error: &ContractBuildError) {
    if let ContractBuildError::Build(ProbeRequestError::Build { source, .. }) = error
        && let BuildError::Failed { evidence } = source.as_ref()
    {
        eprint!("{}", String::from_utf8_lossy(&evidence.stderr));
    }
}

fn write_file(path: &Path, json: &str) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }

    write_export(Some(path), |file| file.write_all(json.as_bytes()))
}

/// Compares the file with the contract. Git can check the file out with other line endings.
fn check_file(path: &Path, json: &str) -> Result<(), Failure> {
    let current = match std::fs::read_to_string(path) {
        Ok(current) => current,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(Failure::operational(format!(
                "could not read `{}`: {error}",
                path.display()
            )));
        }
    };

    if current.replace("\r\n", "\n") == json {
        return Ok(());
    }

    Err(Failure {
        message: format!(
            "`{}` does not match the application; run `cargo upwell contract` to update it",
            path.display()
        ),
        exit_code: CommandExitCode::ValidationFailure,
    })
}
