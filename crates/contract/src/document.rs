//! The contract file.

use std::collections::{BTreeMap, BTreeSet};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::version::schema_requirement;
use crate::{
    CONTRACT_SCHEMA_VERSION, ContractError, JsonValue, Marker, MarkerTypes, ResolveError, TypePath,
};

/// Everything a client generator needs to know about an app.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Contract {
    /// Schema version of the file.
    pub schema: Version,
    /// The services of every protocol, ordered by protocol and name.
    pub services: Vec<Service>,
}

/// A group of operations, such as an HTTP controller or an RPC service.
///
/// `T` is how a type is named: a [`TypePath`] in a contract, and a [`Marker`] in the record that a
/// handler macro writes.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Service<T = TypePath> {
    /// Protocol that defines the attributes and error codes, such as `http`.
    pub protocol: String,
    /// Name of the service in the app.
    pub name: String,
    /// Protocol-owned data, such as the base path of a controller.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: BTreeMap<String, JsonValue>,
    /// The operations, in the order the app declares them.
    pub operations: Vec<Operation<T>>,
}

/// One callable operation.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct Operation<T = TypePath> {
    /// Name of the operation.
    pub name: String,
    /// Protocol-owned data, such as the method and path of a route.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: BTreeMap<String, JsonValue>,
    /// The values a caller sends.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<Input<T>>,
    /// What a successful call returns.
    pub output: Output<T>,
    /// The errors the protocol knows about. Any other error reaches the caller without a typed
    /// body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<ErrorCase<T>>,
}

/// One value a caller sends.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Input<T = TypePath> {
    /// Name of the parameter.
    pub name: String,
    /// Where the protocol puts the value, such as `path` or `json`.
    pub source: String,
    /// Type of the value.
    #[serde(rename = "type")]
    pub ty: T,
    /// Whether the caller sends a stream of values.
    #[serde(default, skip_serializing_if = "is_false")]
    pub stream: bool,
}

/// What a successful call returns.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Output<T = TypePath> {
    /// Type of the value.
    #[serde(rename = "type")]
    pub ty: T,
    /// Whether the call returns a stream of values.
    #[serde(default, skip_serializing_if = "is_false")]
    pub stream: bool,
}

/// One kind of failure.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ErrorCase<T = TypePath> {
    /// The protocol's code, such as `404`. Without one, the body is the same for every code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// What the caller receives with it.
    pub body: ErrorBody<T>,
}

/// The body of a failure.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ErrorBody<T = TypePath> {
    /// No body.
    Empty,
    /// A body of a known type.
    Type(T),
    /// A body whose type the protocol does not know. The caller gets it undecoded.
    Dynamic,
}

impl Contract {
    /// Collects the services of an app in a stable order.
    ///
    /// Services that differ only in their operations are parts of one service, such as the handler
    /// blocks of one controller.
    pub fn new(services: impl IntoIterator<Item = Service>) -> Result<Self, ContractError> {
        let mut services: Vec<_> = services.into_iter().collect();

        services.sort_by(|left, right| {
            (&left.protocol, &left.name).cmp(&(&right.protocol, &right.name))
        });

        services.dedup_by(|part, service| {
            let is_same = (&part.protocol, &part.name, &part.attributes)
                == (&service.protocol, &service.name, &service.attributes);

            if is_same {
                service.operations.append(&mut part.operations);
            }

            is_same
        });

        let contract = Self {
            schema: CONTRACT_SCHEMA_VERSION,
            services,
        };

        contract.validate()?;

        Ok(contract)
    }

    /// Reads a contract file.
    pub fn from_json(json: &str) -> Result<Self, ContractError> {
        /// Read first, because another major version may not have the fields of this one.
        #[derive(Deserialize)]
        struct Header {
            schema: Version,
        }

        let Header { schema } = serde_json::from_str(json)?;
        let required = schema_requirement();

        if !required.matches(&schema) {
            return Err(ContractError::IncompatibleSchema {
                actual: schema,
                required,
            });
        }

        let contract: Self = serde_json::from_str(json)?;

        contract.validate()?;

        Ok(contract)
    }

    /// Writes the contract file. The same contract always gives the same text.
    pub fn to_json(&self) -> Result<String, ContractError> {
        let mut json = serde_json::to_string_pretty(self)?;

        json.push('\n');

        Ok(json)
    }

    fn validate(&self) -> Result<(), ContractError> {
        for service in &self.services {
            let mut names = BTreeSet::new();

            for operation in &service.operations {
                if !names.insert(&operation.name) {
                    return Err(ContractError::DuplicateOperation {
                        protocol: service.protocol.clone(),
                        service: service.name.clone(),
                        operation: operation.name.clone(),
                    });
                }
            }
        }

        Ok(())
    }
}

impl Service<Marker> {
    /// Replaces every marker with the type the compiler printed for it in `module`.
    pub fn resolve(self, module: &str, types: &MarkerTypes) -> Result<Service, ResolveError> {
        let operations = self
            .operations
            .into_iter()
            .map(|operation| operation.resolve(module, types))
            .collect::<Result<_, _>>()?;

        Ok(Service {
            protocol: self.protocol,
            name: self.name,
            attributes: self.attributes,
            operations,
        })
    }
}

impl Operation<Marker> {
    fn resolve(self, module: &str, types: &MarkerTypes) -> Result<Operation, ResolveError> {
        let inputs = self
            .inputs
            .into_iter()
            .map(|input| {
                Ok(Input {
                    ty: types.get(module, &input.ty)?.clone(),
                    name: input.name,
                    source: input.source,
                    stream: input.stream,
                })
            })
            .collect::<Result<_, _>>()?;
        let errors = self
            .errors
            .into_iter()
            .map(|error| {
                Ok(ErrorCase {
                    code: error.code,
                    body: error.body.resolve(module, types)?,
                })
            })
            .collect::<Result<_, _>>()?;

        Ok(Operation {
            name: self.name,
            attributes: self.attributes,
            inputs,
            output: Output {
                ty: types.get(module, &self.output.ty)?.clone(),
                stream: self.output.stream,
            },
            errors,
        })
    }
}

impl ErrorBody<Marker> {
    fn resolve(self, module: &str, types: &MarkerTypes) -> Result<ErrorBody, ResolveError> {
        Ok(match self {
            Self::Empty => ErrorBody::Empty,
            Self::Type(marker) => ErrorBody::Type(types.get(module, &marker)?.clone()),
            Self::Dynamic => ErrorBody::Dynamic,
        })
    }
}

fn is_false(value: &bool) -> bool {
    !value
}

#[cfg(test)]
mod tests;
