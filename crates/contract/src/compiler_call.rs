//! The compiler run that builds the current crate, and a second one that prints its contracts.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{CONTRACT_ENV, MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV, WriteError};

/// Compiler options that matter here and take a value.
const VALUE_OPTIONS: [&str; 7] = [
    "--crate-name",
    "--out-dir",
    "--emit",
    "--json",
    "--error-format",
    "--cap-lints",
    "-C",
];

/// What the compiler that runs the current macro is asked to do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CompilerTask {
    /// Cargo builds a crate that a client could use.
    Build(CompilerCall),
    /// A build cache such as sccache lists the files of a crate, to look for an earlier build.
    ListFiles,
    /// Anything else, such as an editor, documentation or a test build.
    Other,
}

impl CompilerTask {
    pub(crate) fn current() -> Self {
        let arguments: Option<Vec<_>> = env::args_os()
            .skip(1)
            .map(|argument| argument.into_string().ok())
            .collect();

        arguments
            .and_then(expand_files)
            .map_or(Self::Other, Self::new)
    }

    fn new(arguments: Vec<String>) -> Self {
        let is_test = arguments.iter().any(|argument| argument == "--test");
        let arguments = Argument::split(arguments);
        let output = value(&arguments, "--out-dir").map(PathBuf::from);
        let emit = value(&arguments, "--emit");

        match (value(&arguments, "--crate-name"), output) {
            (Some(crate_name), Some(output)) if !is_test => Self::Build(CompilerCall {
                crate_name: crate_name.to_owned(),
                output,
                arguments,
            }),
            (Some(_), None) if emit == Some("dep-info") => Self::ListFiles,
            _ => Self::Other,
        }
    }
}

/// The arguments that Cargo gave the compiler for one crate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CompilerCall {
    arguments: Vec<Argument>,
    crate_name: String,
    output: PathBuf,
}

impl CompilerCall {
    pub(crate) fn crate_name(&self) -> &str {
        &self.crate_name
    }

    /// Whether the crate comes from a registry or a Git repository. Cargo limits the lints of those.
    pub(crate) fn is_external(&self) -> bool {
        value(&self.arguments, "--cap-lints").is_some()
    }

    /// The directory for the crate's contracts, which is separate for every configuration.
    ///
    /// Cargo sets `OUT_DIR` only for a package with a build script. Another package gets a
    /// directory beside the compiler's own output.
    pub(crate) fn contract_directory(&self) -> PathBuf {
        env::var_os("OUT_DIR").map_or_else(
            || self.output.join("upwell").join(self.unit_name()),
            |directory| Path::new(&directory).join("upwell"),
        )
    }

    /// Compiles the crate again and returns the compiler's output for its markers and records.
    ///
    /// `work` keeps the files of this run apart from the build's own.
    pub(crate) fn print_markers(&self, work: &Path) -> Result<String, WriteError> {
        let output = work.join(format!("{}.mir", self.unit_name()));
        let log = work.join("errors.txt");
        let compiler = env::current_exe().map_err(|source| WriteError::file(work, source))?;

        fs::create_dir_all(work).map_err(|source| WriteError::file(work, source))?;

        let result = Command::new(&compiler)
            .args(self.marker_arguments(work))
            .env(CONTRACT_ENV, "1")
            .env(MARKER_COMPILER_ENV.0, MARKER_COMPILER_ENV.1)
            .stdin(Stdio::null())
            .output()
            .map_err(|source| WriteError::file(&compiler, source))?;

        fs::write(&log, &result.stderr).map_err(|source| WriteError::file(&log, source))?;

        if !result.status.success() {
            return Err(WriteError::Compiler { log });
        }

        let text = fs::read_to_string(&output);

        fs::remove_file(&output)
            .and(text)
            .map_err(|source| WriteError::file(&output, source))
    }

    /// The arguments of the build, except those that decide what the compiler writes and where.
    fn marker_arguments(&self, work: &Path) -> Vec<String> {
        let mut arguments = Vec::new();

        for Argument { name, value } in &self.arguments {
            match (name.as_str(), value) {
                ("--emit" | "--json" | "--error-format" | "--cap-lints" | "--out-dir", _) => {}
                ("-C", Some(value)) if value.starts_with("incremental=") => {
                    let directory = work.join("incremental");

                    arguments.push(format!("-Cincremental={}", directory.display()));
                }
                (_, value) => {
                    arguments.push(name.clone());
                    arguments.extend(value.clone());
                }
            }
        }

        arguments.push(format!("--out-dir={}", work.display()));
        arguments.extend(MARKER_COMPILER_ARGS.map(str::to_owned));

        arguments
    }

    /// The compiler's own name for the output, such as `shop-1a2b`.
    fn unit_name(&self) -> String {
        let suffix = self
            .arguments
            .iter()
            .filter(|argument| argument.name == "-C")
            .find_map(|argument| argument.value.as_deref()?.strip_prefix("extra-filename="))
            .unwrap_or_default();

        format!("{}{suffix}", self.crate_name)
    }
}

/// One compiler argument, with its value if it is one of [`VALUE_OPTIONS`].
#[derive(Clone, Debug, Eq, PartialEq)]
struct Argument {
    name: String,
    value: Option<String>,
}

impl Argument {
    /// Finds the values, written as `--name value`, `--name=value`, `-C value` or `-Cvalue`.
    fn split(arguments: Vec<String>) -> Vec<Self> {
        let mut rest = arguments.into_iter();
        let mut split = Vec::new();

        while let Some(argument) = rest.next() {
            let option = VALUE_OPTIONS
                .into_iter()
                .find_map(|name| Some((name, argument.strip_prefix(name)?)));

            split.push(match option {
                Some((name, "")) => Self {
                    name: name.to_owned(),
                    value: rest.next(),
                },
                Some((name, value)) if name == "-C" || value.starts_with('=') => Self {
                    name: name.to_owned(),
                    value: Some(value.trim_start_matches('=').to_owned()),
                },
                _ => Self {
                    name: argument,
                    value: None,
                },
            });
        }

        split
    }
}

fn value<'a>(arguments: &'a [Argument], name: &str) -> Option<&'a str> {
    arguments
        .iter()
        .find(|argument| argument.name == name)?
        .value
        .as_deref()
}

/// Replaces `@file` with the lines of that file. Cargo writes one when a command line is too long.
fn expand_files(arguments: Vec<String>) -> Option<Vec<String>> {
    let mut expanded = Vec::new();

    for argument in arguments {
        match argument.strip_prefix('@') {
            Some(path) => {
                let lines = fs::read_to_string(path).ok()?;

                expanded.extend(lines.lines().map(str::to_owned));
            }
            None => expanded.push(argument),
        }
    }

    Some(expanded)
}

#[cfg(test)]
mod tests;
