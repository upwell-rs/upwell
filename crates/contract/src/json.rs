//! The layout of a contract file.

use serde::Serialize;

use crate::ContractError;

/// Writes the text of a file.
pub(crate) fn write(contract: &impl Serialize) -> Result<String, ContractError> {
    let mut json = serde_json::to_string_pretty(contract)?;

    json.push('\n');

    Ok(json)
}
