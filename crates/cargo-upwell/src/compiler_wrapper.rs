//! The compiler as Cargo runs it while a contract is built.

use std::ffi::OsString;
use std::process::{Command, ExitCode};

use upwell_contract::{CONTRACT_ENV, MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV};

/// Runs the compiler if Cargo called this process in its place, and returns its exit code.
///
/// Cargo passes the compiler and its arguments. This adds what prints the contract, so the features
/// and `cfg` flags are those of the build itself.
pub fn run_compiler_wrapper(arguments: impl IntoIterator<Item = OsString>) -> Option<ExitCode> {
    std::env::var_os(CONTRACT_ENV)?;

    let mut arguments = arguments.into_iter().skip(1);
    let compiler = arguments.next().filter(|argument| argument != "upwell")?;
    let arguments: Vec<_> = arguments.collect();
    let mut command = Command::new(&compiler);

    command.args(&arguments);

    if compiles_app_crate(&arguments) {
        let (variable, value) = MARKER_COMPILER_ENV;

        command.args(MARKER_COMPILER_ARGS).env(variable, value);
    }

    Some(match command.status() {
        Ok(status) => status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from),
        Err(error) => {
            eprintln!(
                "cargo upwell could not run the compiler `{}`: {error}",
                compiler.display()
            );

            ExitCode::FAILURE
        }
    })
}

/// Whether the compiler builds a library or binary, and not a build script, a macro crate or
/// nothing at all. Cargo asks for the compiler's defaults with the crate name `___`.
fn compiles_app_crate(arguments: &[OsString]) -> bool {
    let value = |flag: &str| {
        arguments
            .windows(2)
            .find_map(|pair| (pair[0] == flag).then_some(&pair[1]))
    };

    value("--crate-name").is_some_and(|name| name != "___" && name != "build_script_build")
        && value("--crate-type").is_none_or(|kind| kind != "proc-macro")
}

#[cfg(test)]
mod tests;
