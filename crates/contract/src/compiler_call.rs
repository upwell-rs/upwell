//! The compiler run that builds the current crate, and a second one that prints its contracts.

use std::borrow::Cow;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{self, Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{
    CONTRACT_ENV, CompiledCrate, MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV,
    MARKER_COMPILER_ENV_VALUE, WriteError,
};

/// Name of the directory that has the contracts of a crate.
const DIRECTORY: &str = "upwell";

/// Compiler options that matter here. Each takes a value.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CompilerOption {
    CrateName,
    OutDir,
    Emit,
    Json,
    ErrorFormat,
    CapLints,
    Extern,
    Codegen,
}

impl CompilerOption {
    const ALL: [Self; 8] = [
        Self::CrateName,
        Self::OutDir,
        Self::Emit,
        Self::Json,
        Self::ErrorFormat,
        Self::CapLints,
        Self::Extern,
        Self::Codegen,
    ];

    const fn as_str(self) -> &'static str {
        match self {
            Self::CrateName => "--crate-name",
            Self::OutDir => "--out-dir",
            Self::Emit => "--emit",
            Self::Json => "--json",
            Self::ErrorFormat => "--error-format",
            Self::CapLints => "--cap-lints",
            Self::Extern => "--extern",
            Self::Codegen => "-C",
        }
    }
}

/// What the compiler that runs the current macro is asked to do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CompilerTask {
    /// Cargo builds a crate that a client could use.
    Build(CompilerCall),
    /// A build cache such as sccache lists the files of a crate, to look for an earlier build.
    ListFiles,
    /// Anything else, such as an editor, documentation or a test build.
    Other,
}

impl CompilerTask {
    pub(crate) fn current() -> Result<Self, WriteError> {
        let arguments: Result<Vec<_>, _> = own_arguments(env::args_os())
            .map(|argument| argument.into_string())
            .collect();
        let arguments = arguments.map_err(|argument| WriteError::Argument { argument })?;

        Ok(Self::new(expand_files(arguments)?))
    }

    fn new(arguments: Vec<String>) -> Self {
        let is_test = arguments.iter().any(|argument| argument == "--test");
        let arguments = Argument::split(arguments);
        let output = value(&arguments, CompilerOption::OutDir).map(PathBuf::from);
        let emit = value(&arguments, CompilerOption::Emit);

        match (value(&arguments, CompilerOption::CrateName), output) {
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
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CompilerCall {
    arguments: Vec<Argument>,
    crate_name: String,
    output: PathBuf,
}

impl CompilerCall {
    /// The crate that is built.
    pub(crate) fn compiled_crate(&self) -> CompiledCrate {
        let compiled = CompiledCrate::new(self.crate_name.as_str());
        let has_namesake = values(&self.arguments, CompilerOption::Extern)
            .any(|dependency| dependency_name(dependency) == self.crate_name);

        if has_namesake {
            compiled.with_namesake()
        } else {
            compiled
        }
    }

    /// Whether the crate, which is in the directory `package`, comes from a registry or a Git
    /// repository.
    ///
    /// Cargo limits the lints of those. A project can limit its own too, so a limit that still shows
    /// lints also needs the directory where Cargo keeps other crates.
    pub(crate) fn is_external(&self, package: &Path) -> bool {
        match value(&self.arguments, CompilerOption::CapLints) {
            Some("allow") => true,
            Some(_) => is_cargo_source(package),
            None => false,
        }
    }

    /// The directory for the crate's contracts, which is separate for every configuration.
    ///
    /// Cargo sets `OUT_DIR` only for a package with a build script. Another package gets a
    /// directory beside the compiler's own output. The path is absolute, because the crate includes
    /// the files.
    pub(crate) fn contract_directory(&self) -> Result<PathBuf, WriteError> {
        let directory = env::var_os("OUT_DIR").map_or_else(
            || self.output.join(DIRECTORY).join(self.unit_name()),
            |directory| Path::new(&directory).join(DIRECTORY),
        );

        path::absolute(&directory).map_err(|source| WriteError::file(&directory, source))
    }

    /// Compiles the crate again and returns the compiler's output for its markers and records.
    ///
    /// `work` keeps the files of this run apart from the build's own. The arguments are in a file,
    /// because they can be too long for a command line.
    pub(crate) fn print_markers(&self, work: &Path) -> Result<String, WriteError> {
        let output = work.join(format!("{}.mir", self.unit_name()));
        let arguments = work.join("arguments.txt");
        let log = work.join("errors.txt");
        let compiler =
            env::current_exe().map_err(|source| WriteError::CurrentCompiler { source })?;

        fs::create_dir_all(work).map_err(|source| WriteError::file(work, source))?;
        fs::write(&arguments, self.marker_arguments(work).join("\n"))
            .map_err(|source| WriteError::file(&arguments, source))?;

        let result = Command::new(&compiler)
            .arg(format!("@{}", arguments.display()))
            .env(CONTRACT_ENV, "1")
            .env(MARKER_COMPILER_ENV, MARKER_COMPILER_ENV_VALUE)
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
    fn marker_arguments(&self, work: &Path) -> Vec<Cow<'_, str>> {
        use CompilerOption::*;

        let mut arguments: Vec<Cow<'_, str>> = Vec::new();

        for argument in &self.arguments {
            match argument {
                Argument::Option {
                    option: Emit | Json | ErrorFormat | CapLints | OutDir,
                    ..
                } => {}
                Argument::Option {
                    option: Codegen,
                    value,
                } if value.starts_with("incremental=") => {
                    let directory = work.join("incremental");

                    arguments.push(format!("-Cincremental={}", directory.display()).into());
                }
                Argument::Option { option, value } => {
                    arguments.push(option.as_str().into());
                    arguments.push(value.into());
                }
                Argument::Other(argument) => arguments.push(argument.into()),
            }
        }

        arguments.push(format!("--out-dir={}", work.display()).into());
        arguments.extend(MARKER_COMPILER_ARGS.map(Cow::from));

        arguments
    }

    /// The compiler's own name for the output, such as `shop-1a2b`.
    fn unit_name(&self) -> String {
        let suffix = values(&self.arguments, CompilerOption::Codegen)
            .find_map(|value| value.strip_prefix("extra-filename="))
            .unwrap_or_default();

        format!("{}{suffix}", self.crate_name)
    }
}

/// One compiler argument.
#[derive(Clone, Debug, PartialEq)]
enum Argument {
    /// An option that matters here, with its value.
    Option {
        option: CompilerOption,
        value: String,
    },
    /// Any other argument, as it was given.
    Other(String),
}

impl Argument {
    /// Finds the values, written as `--name value`, `--name=value`, `-C value` or `-Cvalue`.
    fn split(arguments: Vec<String>) -> Vec<Self> {
        let mut rest = arguments.into_iter();
        let mut split = Vec::new();

        while let Some(argument) = rest.next() {
            let option = CompilerOption::ALL
                .into_iter()
                .find_map(|option| Some((option, argument.strip_prefix(option.as_str())?)));
            let value = match option {
                Some((option, "")) => rest.next().map(|value| (option, value)),
                Some((option, value))
                    if option == CompilerOption::Codegen || value.starts_with('=') =>
                {
                    Some((option, value.trim_start_matches('=').to_owned()))
                }
                _ => None,
            };

            split.push(match value {
                Some((option, value)) => Self::Option { option, value },
                None => Self::Other(argument),
            });
        }

        split
    }
}

fn values(arguments: &[Argument], wanted: CompilerOption) -> impl Iterator<Item = &str> {
    arguments.iter().filter_map(move |argument| match argument {
        Argument::Option { option, value } if *option == wanted => Some(value.as_str()),
        Argument::Option { .. } | Argument::Other(_) => None,
    })
}

fn value(arguments: &[Argument], option: CompilerOption) -> Option<&str> {
    values(arguments, option).next()
}

/// The name in the value of `--extern`, such as `shop` in `priv:shop=deps/libshop.rlib`.
fn dependency_name(dependency: &str) -> &str {
    let name = dependency.split('=').next().unwrap_or_default();

    name.rsplit(':').next().unwrap_or_default()
}

/// Whether Cargo keeps the package in its home, in `registry/src` or `git/checkouts`.
fn is_cargo_source(package: &Path) -> bool {
    let folders: Vec<_> = package.iter().collect();

    folders
        .windows(2)
        .any(|pair| pair == ["registry", "src"] || pair == ["git", "checkouts"])
}

/// The arguments without the program.
///
/// Cargo runs Clippy as `clippy-driver rustc ...`. Clippy only accepts the name of the compiler on
/// the command line, and not in a file.
fn own_arguments(arguments: impl Iterator<Item = OsString>) -> impl Iterator<Item = OsString> {
    let is_compiler =
        |argument: &OsString| Path::new(argument).file_stem() == Some(OsStr::new("rustc"));
    let mut arguments = arguments.skip(1).peekable();

    arguments.next_if(is_compiler);

    arguments
}

/// Replaces `@file` with the lines of that file. Cargo writes one when a command line is too long.
fn expand_files(arguments: Vec<String>) -> Result<Vec<String>, WriteError> {
    let mut expanded = Vec::new();

    for argument in arguments {
        match argument.strip_prefix('@') {
            Some(path) => {
                let lines = fs::read_to_string(path)
                    .map_err(|source| WriteError::file(Path::new(path), source))?;

                expanded.extend(lines.lines().map(str::to_owned));
            }
            None => expanded.push(argument),
        }
    }

    Ok(expanded)
}

#[cfg(test)]
mod tests;
