//! Records of handler macros in the compiler's output.

use serde::Deserialize;

use crate::compiler::split_function;
use crate::marker::function_name;
use crate::{ContractError, MarkerTypes, RawContract};

const RECORD_PREFIX: &str = "__upwell_service_";

/// Names the generated function that returns a record, after the parts that make it unique in its
/// crate. See [`Marker::new`](crate::Marker::new).
#[must_use]
pub fn record_function<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    function_name(RECORD_PREFIX, parts)
}

/// Reads every record in the output of a build of `crate_name` with
/// [`MARKER_COMPILER_ARGS`](crate::MARKER_COMPILER_ARGS).
///
/// A service that cannot be described does not affect the others.
#[must_use]
pub fn read_contracts(output: &str, crate_name: &str) -> Vec<Result<RawContract, ContractError>> {
    let types = MarkerTypes::read(output, crate_name);
    let mut lines = output.lines();
    let mut contracts = Vec::new();

    while let Some(line) = lines.next() {
        let Some((module, function)) = record_path(line) else {
            continue;
        };
        let record = lines
            .by_ref()
            .take_while(|line| *line != "}")
            .find_map(returned_text);

        contracts.push(match record {
            Some(record) => RawContract::resolve(&record, module, &types)
                .map_err(|error| in_service(&record, error)),
            None => Err(ContractError::MissingRecord {
                function: function.to_owned(),
            }),
        });
    }

    contracts
}

/// Names the service of the record in the error, if the record has a name.
fn in_service(record: &str, error: ContractError) -> ContractError {
    /// The part of a record that names its service.
    #[derive(Deserialize)]
    struct Named {
        name: String,
    }

    match serde_json::from_str(record) {
        Ok(Named { name }) => ContractError::Service {
            service: name,
            source: Box::new(error),
        },
        Err(_) => error,
    }
}

/// The module and function name in a line such as `fn orders::__upwell_service_x() -> &str {`.
fn record_path(line: &str) -> Option<(&str, &str)> {
    let path = line.strip_prefix("fn ")?.strip_suffix("() -> &str {")?;
    let (module, name) = split_function(path);

    name.starts_with(RECORD_PREFIX).then_some((module, name))
}

/// The string in a line such as `_0 = const "{\"name\":\"Orders\"}";`.
fn returned_text(line: &str) -> Option<String> {
    let literal = line
        .trim_start()
        .strip_prefix("_0 = const \"")?
        .strip_suffix("\";")?;

    unescape(literal)
}

/// Reverses the `Debug` form of a string.
fn unescape(literal: &str) -> Option<String> {
    let mut text = String::with_capacity(literal.len());
    let mut characters = literal.chars();

    while let Some(character) = characters.next() {
        text.push(match character {
            '\\' => match characters.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '0' => '\0',
                'u' => {
                    let code: String = characters
                        .by_ref()
                        .skip(1)
                        .take_while(|character| *character != '}')
                        .collect();

                    char::from_u32(u32::from_str_radix(&code, 16).ok()?)?
                }
                escaped => escaped,
            },
            character => character,
        });
    }

    Some(text)
}

#[cfg(test)]
mod tests;
