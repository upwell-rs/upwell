//! The contract of a service of any protocol.

use std::collections::{BTreeMap, BTreeSet};

use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::{
    CONTRACT_SCHEMA_VERSION, ContractError, Marker, MarkerTypes, ProtocolId, json, version,
};

/// What a reader checks first, because an incompatible version may not have the fields of this one.
#[derive(Deserialize)]
pub(crate) struct Header {
    pub(crate) protocol: ProtocolId,
}

impl Header {
    pub(crate) fn read(json: &str) -> Result<Self, ContractError> {
        /// The only field that every version has.
        #[derive(Deserialize)]
        struct Schema {
            schema: Version,
        }

        let Schema { schema } = serde_json::from_str(json)?;
        let required = version::compatible(&CONTRACT_SCHEMA_VERSION);

        if !required.matches(&schema) {
            return Err(ContractError::IncompatibleSchema {
                actual: schema,
                required,
            });
        }

        Ok(serde_json::from_str(json)?)
    }
}

/// What names the service of a record, even if the rest cannot be used.
pub(crate) struct ServiceName {
    pub(crate) protocol: String,
    pub(crate) name: String,
}

impl ServiceName {
    pub(crate) fn read(json: &str) -> Result<Self, ContractError> {
        let Header { protocol } = Header::read(json)?;
        let Named { name } = serde_json::from_str(json)?;

        Ok(Self {
            protocol: protocol.name,
            name,
        })
    }
}

/// The name of a service or an operation.
#[derive(Deserialize)]
struct Named {
    name: String,
}

/// A contract whose protocol-owned part is kept as it was written.
///
/// Tools use it to handle the contracts of protocols they do not know.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RawContract {
    schema: Version,
    protocol: ProtocolId,
    name: String,
    attributes: Box<RawValue>,
    operations: Vec<Box<RawValue>>,
}

impl RawContract {
    /// Reads a contract, or the record that a handler macro wrote.
    pub fn from_json(json: &str) -> Result<Self, ContractError> {
        Header::read(json)?;

        let contract: Self = serde_json::from_str(json)?;

        contract.validate()?;

        Ok(contract)
    }

    /// Reads a record and replaces every marker with the type the compiler printed for it in
    /// `module`.
    ///
    /// A marker can stand for a whole string anywhere in the record. That includes the protocol's
    /// own part, so a protocol can name a type there. Names that start with `__upwell_type_` are
    /// reserved for markers.
    pub fn resolve(record: &str, module: &str, types: &MarkerTypes) -> Result<Self, ContractError> {
        let parts = record.split('"').enumerate();
        let mut json = String::with_capacity(record.len());

        for (index, part) in parts {
            let is_whole_string = !json.ends_with('\\') && !part.ends_with('\\');

            if index > 0 {
                json.push('"');
            }

            match Marker::from_function(part).filter(|_| is_whole_string) {
                Some(marker) => {
                    let quoted = serde_json::to_string(types.get(module, &marker)?)?;

                    json.push_str(&quoted[1..quoted.len() - 1]);
                }
                None => json.push_str(part),
            }
        }

        Self::from_json(&json)
    }

    /// Name of the protocol.
    #[must_use]
    pub fn protocol(&self) -> &str {
        &self.protocol.name
    }

    /// Name of the service.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Adds the operations of another contract, if both describe parts of one service.
    ///
    /// An app can declare a service in several handler blocks. They agree on everything but their
    /// operations. After an error, this contract is as it was.
    pub fn join(&mut self, other: Self) -> Result<Joined, ContractError> {
        let own_operations = self.operations.len();
        let is_same_service = self.schema == other.schema
            && self.protocol == other.protocol
            && self.name == other.name
            && is_same_json(self.attributes.get(), other.attributes.get())?;

        if !is_same_service {
            return Ok(Joined::OtherService(other));
        }

        self.operations.extend(other.operations);

        if let Err(error) = self.validate() {
            self.operations.truncate(own_operations);

            return Err(error);
        }

        Ok(Joined::Added)
    }

    /// Writes the contract file.
    pub fn to_json(&self) -> Result<String, ContractError> {
        json::write(self)
    }

    fn validate(&self) -> Result<(), ContractError> {
        let mut names = BTreeSet::new();

        for name in [&self.protocol.name, &self.name] {
            if !is_file_name(name) {
                return Err(ContractError::InvalidName { name: name.clone() });
            }
        }

        for operation in &self.operations {
            let Named { name } = serde_json::from_str(operation.get())?;

            if names.contains(&name) {
                return Err(ContractError::DuplicateOperation {
                    protocol: self.protocol.name.clone(),
                    service: self.name.clone(),
                    operation: name,
                });
            }

            names.insert(name);
        }

        Ok(())
    }
}

/// The result of [`RawContract::join`].
#[derive(Clone, Debug)]
#[must_use]
#[non_exhaustive]
pub enum Joined {
    /// The contract has the operations of both.
    Added,
    /// The other contract describes another service, and is returned.
    OtherService(RawContract),
}

/// Compares the values, because a protocol's map can be written in any order.
///
/// Numbers are compared as they are written. A parsed number can lose digits.
fn is_same_json(first: &str, second: &str) -> Result<bool, ContractError> {
    if first.starts_with('{') && second.starts_with('{') {
        let first: BTreeMap<String, &RawValue> = serde_json::from_str(first)?;
        let second: BTreeMap<String, &RawValue> = serde_json::from_str(second)?;

        return Ok(first.keys().eq(second.keys())
            && are_same_json(first.into_values(), second.into_values())?);
    }

    if first.starts_with('[') && second.starts_with('[') {
        let first: Vec<&RawValue> = serde_json::from_str(first)?;
        let second: Vec<&RawValue> = serde_json::from_str(second)?;

        return Ok(first.len() == second.len() && are_same_json(first, second)?);
    }

    Ok(first == second)
}

fn are_same_json<'a>(
    first: impl IntoIterator<Item = &'a RawValue>,
    second: impl IntoIterator<Item = &'a RawValue>,
) -> Result<bool, ContractError> {
    let pairs = first.into_iter().zip(second);

    for (first, second) in pairs {
        if !is_same_json(first.get(), second.get())? {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Whether every system can have a file with the name.
fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && !is_windows_device(name)
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

/// Whether Windows opens a device instead of a file with the name, whatever its extension.
fn is_windows_device(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let port = name.strip_prefix("com").or(name.strip_prefix("lpt"));

    matches!(name.as_str(), "aux" | "con" | "nul" | "prn")
        || port.is_some_and(|number| matches!(number.as_bytes(), [b'0'..=b'9']))
}

#[cfg(test)]
mod tests;
