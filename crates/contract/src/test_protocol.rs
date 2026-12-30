//! A protocol for unit tests.

use super::*;
use semver::Version;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Http;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(crate) struct Controller {
    path: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(crate) struct Route {
    method: String,
    path: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Source {
    Path,
}

impl Protocol for Http {
    type Service = Controller;
    type Operation = Route;
    type Input = Source;
    type Output = ();
    type Error = u16;

    const NAME: &'static str = "http";
    const VERSION: Version = Version::new(2, 1, 0);
}

pub(crate) fn contract(name: &str, operations: &[&str]) -> Contract<Http> {
    let operations = operations.iter().map(|name| {
        let route = Route {
            method: "GET".to_owned(),
            path: "/{id}".to_owned(),
        };
        let output = Output::new(TypePath::new("::shop::Order"), ());
        let problem = ErrorBody::Type(TypePath::new("::shop::Problem"));
        let mut operation = Operation::new(*name, route, output);

        operation.inputs = vec![Input::new("id", TypePath::new("u64"), Source::Path)];
        operation.errors = vec![
            ErrorCase::new(problem, 404),
            ErrorCase::new(ErrorBody::Dynamic, 500),
        ];

        operation
    });

    Contract::new(
        name,
        Controller {
            path: "/orders".to_owned(),
        },
        operations.collect(),
    )
}
