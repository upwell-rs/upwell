# upwell-contract

> The file that describes a service, so that a client can be generated without the app.

Part of the [Upwell](../../README.md) framework.

## Role

A contract describes one service, such as an HTTP controller: its operations, the types a caller
sends and receives, and its errors. Every type has the path a client can import it by, such as
`::shop_types::Order`. If a client cannot reach a type, using it is an ordinary Rust error there.

The paths come from the compiler, so nothing reads Rust source or repeats the rules of imports,
`cfg` or macros. A handler macro generates a record and one empty marker function per type, the
compiler prints them, and this crate puts the printed paths in the record. The crate documentation
describes the steps.

## Usage

An app puts `upwell::finish!()` in the crate that has the handlers. Every build of that crate then
writes `upwell/<protocol>/<service>.json` in its `OUT_DIR`. No command is needed. The macro's
documentation describes the folder of a client in another crate.

A protocol defines its own part of the file as Rust types:

```rust
use serde::{Deserialize, Serialize};
use upwell_contract::{Contract, Protocol};

/// The HTTP protocol.
#[derive(Clone, Debug, PartialEq)]
struct Http;

/// What HTTP knows about a controller.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Controller {
    path: String,
}

/// What HTTP knows about a route.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Route {
    method: String,
    path: String,
}

/// The part of the request that carries a value.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    Path,
    Query,
    Json,
}

/// The status of a response.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Status(u16);

impl Protocol for Http {
    type Service = Controller;
    type Operation = Route;
    type Input = Source;
    type Output = Status;
    type Error = Status;

    const NAME: &'static str = "http";
    const VERSION: semver::Version = semver::Version::new(1, 0, 0);
}

fn read(json: &str) -> Result<Contract<Http>, upwell_contract::ContractError> {
    Contract::from_json(json)
}
```

## Internal role

The crate reads and writes the shared part of a contract. `RawContract` handles the file of any
protocol: it fills in the type paths and copies the protocol's own part unchanged.

`write_contracts` runs inside the build, from `finish!`. A macro sees types only as they are
written, so it runs the compiler a second time with the arguments that Cargo gave the first run.
Printing the paths needs two unstable compiler options, so that run sets `RUSTC_BOOTSTRAP=1` on a
stable toolchain, as `cargo expand` does. The app's own build does not.

The shared part and each protocol's part have their own versions, independent of the package
version. The minor rises for additions older readers can ignore and the major for breaking changes.
A reader accepts its own major versions only. Before 1.0, the patch and the minor take those roles.
The shared part is at 0.1 until the first protocols use it.

## Limits

- A dependency that the app renames with `extern crate a as b` gets the path `::b`. One renamed in
  `Cargo.toml` keeps its real name.
- For a type of another crate, the compiler follows public re-exports. For a type of the app's own
  crate it prints the module that declares the type, even if the module is private and the type is
  re-exported elsewhere. A client cannot use that path, so put the types in a library
  crate. In an app that is itself a library, a public module works too.
- The compiler does not print every lifetime: `Cow<'static, str>` becomes `Cow<'_, str>`. That works
  for an argument, but a client that needs the lifetime does not compile. Use an owned type there.
- `&(dyn A + B)` loses its parentheses and does not compile in a client. `Box<dyn A + B>` keeps its
  meaning.
- A type alias is replaced by the type it stands for.
- One type can have at most 32 paths in it.

## Feature flags

None.
