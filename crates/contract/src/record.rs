//! Records of services in the compiler's output.

use crate::compiler::split_function;
use crate::marker::function_name;
use crate::{ContractError, Marker, MarkerTypes, Service};

const RECORD_PREFIX: &str = "__upwell_service_";

/// Names the generated function that returns a record, after the parts that make it unique in its
/// crate. See [`Marker::new`].
pub fn record_function<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    function_name(RECORD_PREFIX, parts)
}

/// Reads every service in the output of a build of `crate_name` with
/// [`MARKER_COMPILER_ARGS`](crate::MARKER_COMPILER_ARGS).
pub fn read_services(output: &str, crate_name: &str) -> Result<Vec<Service>, ContractError> {
    let types = MarkerTypes::read(output, crate_name)?;
    let mut lines = output.lines();
    let mut services = Vec::new();

    while let Some(line) = lines.next() {
        let Some((module, function)) = record_path(line) else {
            continue;
        };
        let json = lines
            .by_ref()
            .take_while(|line| *line != "}")
            .find_map(returned_text)
            .ok_or_else(|| ContractError::MissingRecord {
                function: function.to_owned(),
            })?;
        let record: Service<Marker> =
            serde_json::from_str(&json).map_err(|source| ContractError::Record {
                function: function.to_owned(),
                source,
            })?;

        services.push(record.resolve(module, &types)?);
    }

    Ok(services)
}

impl Service<Marker> {
    /// The text that the record function returns.
    pub fn to_record(&self) -> Result<String, ContractError> {
        Ok(serde_json::to_string(self)?)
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
