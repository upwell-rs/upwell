//! Records of handler macros in the compiler's output.

use std::iter;

use crate::marker_types::FunctionPath;
use crate::raw::ServiceName;
use crate::{CompiledCrate, ContractError, MarkerTypes, RawContract, marker};

const RECORD_PREFIX: &str = "__upwell_service_";

/// Names the generated function that returns a record, after the parts that make it unique in its
/// crate. See [`Marker::new`](crate::Marker::new).
#[must_use]
pub fn record_function<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    marker::function_name(RECORD_PREFIX, parts)
}

/// Reads every record in the output of a build of `compiled` with
/// [`MARKER_COMPILER_ARGS`](crate::MARKER_COMPILER_ARGS).
///
/// A service that cannot be described does not affect the others.
pub fn read_contracts(
    output: &str,
    compiled: &CompiledCrate,
) -> impl Iterator<Item = Result<RawContract, ContractError>> {
    let types = MarkerTypes::read(output, compiled);
    let mut lines = output.lines();

    iter::from_fn(move || {
        let FunctionPath { module, name } = lines.by_ref().find_map(record_path)?;
        let record = lines
            .by_ref()
            .take_while(|line| *line != "}")
            .find_map(returned_text);

        Some(match record {
            Some(record) => RawContract::resolve(&record, module, &types)
                .map_err(|error| in_service(&record, error)),
            None => Err(ContractError::MissingRecord {
                function: name.to_owned(),
            }),
        })
    })
}

/// Names the service of the record in the error, if the record has a name.
fn in_service(record: &str, error: ContractError) -> ContractError {
    match ServiceName::read(record) {
        Ok(service) => ContractError::Service {
            protocol: service.protocol,
            service: service.name,
            source: Box::new(error),
        },
        Err(_) => error,
    }
}

/// The path of the function in a line such as `fn orders::__upwell_service_x() -> &str {`.
///
/// The rest of the line does not matter. A record that is printed in another way is then reported
/// instead of overlooked.
fn record_path(line: &str) -> Option<FunctionPath<'_>> {
    let (path, _) = line.strip_prefix("fn ")?.split_once('(')?;
    let path = FunctionPath::new(path);

    path.name.starts_with(RECORD_PREFIX).then_some(path)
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
