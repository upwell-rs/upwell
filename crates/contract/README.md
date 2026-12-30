# upwell-contract

> The file that describes an app's operations, so that a client can be generated without the app.

Part of the [Upwell](../../README.md) framework.

## Role

A contract lists the services of an app: their operations, the types a caller sends and receives,
and the errors each protocol knows about. Every type has the path a client can import it by, such as
`::shop_types::Order`. If a client cannot reach a type, using it is an ordinary Rust error there.

The paths come from the compiler, so nothing reads Rust source or repeats the rules of imports,
`cfg` or macros. A handler macro generates a record and one empty marker function per type, the
compiler prints them, and this crate puts the printed paths in the record. The crate documentation
describes the steps.

## Usage

Applications do not use it directly. `cargo upwell contract` writes the file, and tools read it with
`Contract::from_json`.

## Internal role

Protocols own the meaning of `attributes`, input sources and error codes. The contract carries them
without reading them.

Printing the paths needs two unstable compiler options, so the build for the contract sets
`RUSTC_BOOTSTRAP=1` on a stable toolchain, as `cargo expand` does. The app's own build does not.

The schema has its own version, independent of the package version: the minor rises for additions
older readers can ignore and the major for breaking changes. A reader accepts its own major version
only.

## Limits

- A dependency that the app renames with `extern crate a as b` gets the path `::b`. One renamed in
  `Cargo.toml` keeps its real name.
- A type alias is replaced by the type it stands for.
- One type can have at most 32 paths in it.

## Feature flags

| Feature | Effect |
|---|---|
| `document` (default) | The contract file and everything that reads it. Without it, only the function that generated code calls is left, with no dependencies. |
