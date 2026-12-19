# upwell-rpc-macros

> The Upwell RPC daemon macros: `#[service]`, `#[handlers]`, `#[rpc]`.

Part of the [Upwell](../../README.md) framework — the per-protocol macro crate for the native RPC
plugin.

## Role

A `proc-macro = true` crate holding the RPC-protocol-specific macros. Because they emit
protocol types (`::upwell_rpc::*`), they can't live in the
protocol-agnostic `upwell-macros`, so they get their own crate built on the shared
[`upwell-macros-core`](../macros-core) codegen via its extension seam:

- `#[service]` is a **router component** — a `#[component]` (field-injected singleton) plus a service
  header, its `{Service}Rpcs` slice, its `ServiceDescriptor`, and (under `client`) the generated
  `{Service}Client<C>`. Expands via `expand_component` with the `Router` extension.
- `#[handlers]` is `MethodArgs<Rpcs>` — the base impl macro (`#[methods]`: `#[init]` + `#[hook]`)
  plus the RPC extension that registers each `#[rpc]` method into the service's slice and contributes
  the client methods. Several `#[handlers]` blocks merge with no coordination.
- `#[rpc]` marks a method inside a `#[handlers]` impl; a marker stripped by `#[handlers]` (used
  standalone it emits a `compile_error!`).

`app!` is **not** here — it is the protocol-agnostic named application macro in
`upwell-macros`, selecting the protocol via a `protocol:` field.

## Usage

Depend on [`upwell-rpc`](../rpc/README.md), which re-exports these — you rarely name this crate
directly. They arrive as
attributes on your service types:

```rust
use upwell_rpc::{handlers, rpc, service, Payload};

#[service(id = "notifications", version = "0.1")]
struct Notifications;

#[handlers]
impl Notifications {
    #[rpc]
    async fn notify(&self, Payload(req): Payload<NotifyRequest>) -> NotifyResponse {
        // ...
    }
}
```

## Internal role

Built on [`upwell-macros-core`](../macros-core), reusing `expand_component`, `methods::expand`,
`MethodArgs`, `Paths`, and the `run` parse-and-expand harness. It is re-exported by
[`upwell-rpc`](../rpc) (`pub use upwell_rpc_macros::{handlers, rpc, service}`), which the
generated protocol types are rooted at `::upwell_rpc` and core vocabulary at `::upwell`.

## Feature flags

| Feature | Effect |
|---|---|
| `client` | Emit the generated RPC client (the `cfg!(feature = "client")` gates in `#[service]`/`#[handlers]`). Forwards to `upwell-macros-core/client`. |
| `di-check` | Emit the compile-time dependency-injection assertions. Forwards to `upwell-macros-core/di-check`. |
