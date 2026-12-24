# upwell-spec

> The protocol-neutral service-spec contract of Upwell.

Part of the [Upwell](../../README.md) framework. A `#[spec]` trait describes a service by its
operations; this crate holds the types that description lowers to.

## Role

The crate has no dependencies and builds for `wasm32-unknown-unknown`, so a browser client can
share the spec types of a server. It defines:

- `Operation`, with the operation's name, call `Shape`, and input, output and error types, none of
  them bounded by a serialization trait;
- `Shape`, the call shape of an operation;
- `OpDescriptor` and `SpecDescriptor`, the static descriptions of an operation and of a spec, built with
  `const` constructors that generated code and hand-written specs share;
- `SpecClient`, what every generated client offers beside its operations: a constructor over an
  owned, shared or borrowed transport, and access to that transport;
- `CallableWith`, a sealed marker that a call context can carry an operation.

## Usage

Applications use it through the `upwell` facade as `upwell::spec`. A protocol crate decides how
its operations are called and encoded.
