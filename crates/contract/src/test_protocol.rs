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
    let operations = operations.iter().map(|name| Operation {
        name: (*name).to_owned(),
        attributes: Route {
            method: "GET".to_owned(),
            path: "/{id}".to_owned(),
        },
        inputs: vec![Input {
            name: "id".to_owned(),
            ty: TypePath::new("u64"),
            stream: false,
            attributes: Source::Path,
        }],
        output: Output {
            ty: TypePath::new("::shop::Order"),
            stream: false,
            attributes: (),
        },
        errors: vec![
            ErrorCase {
                body: ErrorBody::Type(TypePath::new("::shop::Problem")),
                attributes: 404,
            },
            ErrorCase {
                body: ErrorBody::Dynamic,
                attributes: 500,
            },
        ],
    });

    Contract::new(
        name,
        Controller {
            path: "/orders".to_owned(),
        },
        operations.collect(),
    )
}
