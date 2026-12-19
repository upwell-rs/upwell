# Upwell

Upwell is a Rust framework for building long-running daemons and network services from strongly
typed components, services, and generated infrastructure — with compile-time dependency injection,
typed config, and typed clients generated from the same source of truth.

The goal is to make service development feel like writing ordinary Rust business logic while
Upwell handles dependency wiring, endpoint registration, lifecycle, config, and the client SDK.

Unlike fully convention-driven frameworks, Upwell does not require ownership of your entrypoint
or runtime. A named application can generate the standard process runner, while direct lifecycle
and builder APIs keep custom startup, runtime construction, and deployment under your control.

> Upwell is pre-1.0: the APIs below are implemented and exercised by the examples, but macro
> syntax and semantics may still evolve.

## Philosophy

> Boilerplate should be generated. Ownership should remain explicit.

Upwell embraces code generation and metadata discovery to remove repetitive infrastructure while
keeping behavior inspectable, customizable, and overridable. It aims to sit between minimal runtime
libraries and fully managed application containers:

* More automation than low-level runtime libraries
* More explicitness than large convention-driven frameworks
* Strongly typed Rust APIs instead of stringly-typed configuration
* Convention-assisted, not convention-required

## Highlights

* **Compile-time dependency injection** — components and services are field-injected; a missing
  provider is a `cargo check` error (via the default `di-check` feature), not a runtime panic.
* **Protocols beside a core** — the protocol-agnostic app/DI core lives here; the native **RPC
  daemon** (`upwell-rpc`), the **axum/HTTP** protocol (`upwell-axum`) and the job scheduler
  (`upwell-jobs`) are separate crates built on it, in their own repositories:
  [`upwell-rs/upwell-rpc`](https://github.com/upwell-rs/upwell-rpc), [`upwell-rs/upwell-http`](https://github.com/upwell-rs/upwell-http) and [`upwell-rs/upwell-jobs`](https://github.com/upwell-rs/upwell-jobs). Add the ones you need, side by side.
* **Typed config** — `#[config]` types bound from a merged TOML/YAML tree, with `#[default]`s,
  `${VAR}`/`${@dir}` templating, and live reload hooks.
* **Generated typed clients** — every service/controller yields a transport-generic Rust client from
  its own definition; the HTTP client additionally generates a **wasm/TypeScript browser client**
  (REST + STOMP) with no hand-written bindings.
* **WebSockets & STOMP** — `#[controller(ws = ..)]` message handlers and a STOMP pub/sub broker with
  a typed `#[topics]` contract shared by server and client.
* **Generated or user-owned runtime** — a named application generates the standard CLI runner, but
  Upwell never requires ownership of `main`; direct lifecycle and builder APIs remain available.

## Installation

```sh
cargo add upwell
```

Protocols are separate crates in their own repositories ([`upwell-rs/upwell-rpc`](https://github.com/upwell-rs/upwell-rpc), [`upwell-rs/upwell-http`](https://github.com/upwell-rs/upwell-http), [`upwell-rs/upwell-jobs`](https://github.com/upwell-rs/upwell-jobs)). They depend on `upwell`; add the one you use next to it. Until they are published to crates.io, depend on them as git dependencies (`cargo add --git https://github.com/upwell-rs/upwell-rpc upwell-rpc`):

```sh
cargo add upwell upwell-axum   # HTTP
cargo add upwell upwell-rpc    # native RPC daemon
cargo add upwell upwell-jobs   # job scheduler
```

Each protocol crate carries its own features, documented in its repository (`client`, `reqwest`, `hyper`, `tungstenite`, `ws`,
`multipart`, `openapi*`, `uuid`, `wasm-ts`, ...). `upwell-axum-json-ws` and `upwell-axum-stomp`
add the JSON-envelope and STOMP WebSocket protocols. The `upwell` crate itself has these features
(`cli` and `di-check` are enabled by default):

| Feature | Enables |
|---|---|
| `cli` *(default)* | generated Clap parsers and `run`/`run_with` for named applications |
| `tooling` | target-local projection of prepared application metadata; independent of `cli` |
| `yaml` | YAML config sources alongside TOML |
| `watch` | reload config on file change |
| `serde` | serialize redacted runtime transition reports for tooling and telemetry |
| `tracing-subscriber` | the `init_tracing` helper and the `ScopeLogLayer` scope log capture |
| `rayon` | carry the invocation context into rayon pools (`upwell::context::rayon`) |
| `di-check` *(default)* | compile-time DI graph validation |

## Cargo tooling

Install `cargo-upwell` to initialize projects and inspect tooling-enabled applications:

```sh
cargo install cargo-upwell
cargo upwell init my-service
cargo upwell check
cargo upwell inspect
```

Generate dynamic shell registration and source the output from the shell startup file:

```sh
cargo upwell completions generate zsh
cargo upwell completions generate bash
cargo upwell completions generate fish
```

For Fish, install the registration with:

```fish
cargo upwell completions generate fish > ~/.config/fish/conf.d/cargo-upwell.fish
source ~/.config/fish/conf.d/cargo-upwell.fish
```

Fish must source the registration at startup because completing `cargo upwell` autoloads Cargo's
completion file, not `cargo-upwell.fish`. The `conf.d` location supports both `cargo-upwell …` and
`cargo upwell …` in every new shell. Regenerate shell registration after upgrading `cargo-upwell`
because Clap's dynamic shell protocol may change.

Completions include the static command tree plus cached workspace packages, binaries, features,
resources, contributors, plugins, scopes, and facets. Successful `inspect`, `export`, `graph`, and
`explain` probes refresh the latest selected target on a best-effort basis;
`cargo upwell completions refresh` refreshes it explicitly and reports cache failures. Pressing Tab
never builds the workspace or executes application code. On macOS snapshots live under
`~/Library/Caches/org.upwell-rs.Upwell/completions/v1/`; Cargo `OUT_DIR` is deliberately avoided
because its hashed path changes across packages, features, targets, and profiles.

`cargo upwell templates` merges built-ins with an optional user catalog. On macOS the default file
is `~/Library/Application Support/org.upwell-rs.Upwell/catalog.toml`. A missing default file is
treated as an empty user catalog; an explicit `--catalog` path must exist and validate. User
templates override built-ins by stable ID, relative paths resolve from the catalog file, and Git
sources accept at most one branch, tag, or revision. Tool entries are metadata-only. See
`crates/cargo-upwell/catalog.example.toml` for the schema.

`cargo upwell --version` reports the binary and tooling-schema versions, Git commit and dirty state
when available, build target/profile, and Rust compiler version.

## An HTTP service

Put your controllers and components in the library (`lib.rs`) so the crate can also compile to a
browser client; keep `main.rs` as a thin bootstrap.

```rust
// lib.rs — the app surface
use upwell_axum::prelude::*;
use upwell::prelude::*;

/// A response body. `#[dto]` derives serde (+ TypeScript types on wasm) and marks it wire data.
#[dto]
pub struct Greeting {
    pub message: String,
}

/// A singleton dependency, field-injected into the controller.
#[component(by_value)]
#[derive(Clone)]
pub struct Greeter;

/// A controller mounted at `/greet`.
#[controller(path = "/greet")]
pub struct GreetController {
    greeter: Greeter,
}

#[handlers]
impl GreetController {
    /// `GET /greet/{who}` — mixes the axum `Path` extractor with the controller's own state.
    #[get("/{who}")]
    async fn greet(&self, Path(who): Path<String>) -> Json<Greeting> {
        Json(Greeting { message: format!("Hello, {who}!") })
    }
}
```

```rust
// main.rs — declare the generated host and delegate the standard process entry
use upwell_axum::prelude::*;
use upwell::prelude::*;

// Anchor the library so its self-registering `#[controller]`s are linked in.
extern crate my_service;

app! {
    app HttpApplication {
        name: "my-service",
        protocol: Axum,
        serve(_context, app) {
            app.serve_configured().await
        },
    }
}

#[tokio::main]
async fn main() -> Result<(), upwell::CliError> {
    HttpApplication::run().await
}
```

`Axum` always binds `[axum]`; every field has an environment-aware default, so the example
serves on `127.0.0.1:3000` even without a config file. Override listener and server-wide limits in
`application.toml` (or with the corresponding `AXUM_*` environment variables):

```toml
[axum]
bind = "0.0.0.0"
port = 8080
max_request_body_bytes = 2097152
request_timeout_ms = 30000
graceful_shutdown_timeout_ms = 30000
```

## An RPC daemon

```rust
use upwell_rpc::{Inject, Payload, handlers, service};
use upwell::{Cfg, Dep};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct NotifyRequest { pub message: String }

#[service(id = "notifications", version = "0.1")]
pub struct Notifications {
    #[config("app.greet")]
    config: Cfg<GreetConfig>,
}

#[handlers]
impl Notifications {
    #[rpc]
    async fn notify(
        &self,
        Payload(req): Payload<NotifyRequest>,
        Inject(db): Inject<Dep<DbConnection>>,
    ) -> NotifyResponse {
        // field-injected config + route-level DI, both resolved at compile time
        // ...
    }
}
```

```rust
use upwell_rpc::prelude::*;
use upwell::prelude::*;

app! {
    app NotifyApplication {
        name: "notifyd",
        protocol: Rpc,
        serve(_context, app) {
            let transport = TcpTransport::bind("127.0.0.1:7000").await?;

            app.serve(transport).await
        },
    }
}

#[tokio::main]
async fn main() -> Result<(), upwell::CliError> {
    NotifyApplication::run().await
}
```

Both `#[service]`/`#[handlers]`/`#[rpc]` (RPC) and `#[controller]`/`#[handlers]`/`#[get]` (HTTP)
share the same base machinery: `#[component]` dependencies, `#[config]` values, `Inject<T>`
route-level DI, and `#[hook(..)]` lifecycle/config-reload hooks.
Runtime transitions (config reloads that change the component graph) expose proposal, decision,
outcome and retirement hooks; see the [transition hooks guide](docs/transition-hooks.md).

## Typed clients

Every service and controller generates a transport-generic Rust client from its own definition, so
the client can never drift from the server:

```rust
use upwell_axum::client::ReqwestClient;

let client = GreetControllerClient::new(ReqwestClient::new("http://localhost:3000"));
let greeting = client.greet("world".into()).await?; // -> Greeting, fully typed
```

Both native HTTP backends store a generic interceptor value directly:

```rust
use upwell_axum::client::{ClientInterceptor, ReqwestClient};
use upwell_axum::http;

struct Hooks;

impl ClientInterceptor for Hooks {
    fn on_request(&self, request: &mut http::request::Parts) {
        request.headers.insert("authorization", "Bearer token".parse().unwrap());
    }

    fn on_response(&self, response: &mut http::response::Parts) {
        tracing::debug!(status = %response.status, "client response");
    }

    fn on_error<E>(&self, error: &upwell::client::ClientError<http::StatusCode, E>) {
        tracing::error!(%error, "client call failed");
    }
}

let transport = ReqwestClient::new("http://localhost:3000").with_interceptor(Hooks);
let client = GreetControllerClient::new(transport);
```

A route the client can't express (e.g. a streamed body over HTTP/1.1) is simply absent from the
generated client — a protocol limit expressed as a compile error at the call site, never a wrong
call.

### Browser (wasm / TypeScript) clients

The same controller crate compiles to `wasm32-unknown-unknown` as a **browser client** — one
`wasm-pack build` at the wasm target, no separate crate, no hand-written `#[wasm_bindgen]`. The
server code is `cfg`-stripped; only the generated client survives, exported to JS under the
controller's own name with TypeScript types from your `#[dto]`s.

```js
import init, {
  Connection,
  GreetControllerClient,
  StompConnectOptions,
} from "./pkg";
await init();

// One shared Connection backs every client — one HTTP pool (+ cookies) and, for STOMP, one socket.
const conn = new Connection("http://localhost:3000");
conn.onRequest((request) => request.setHeader("authorization", "Bearer token"));
conn.onResponse((response) => console.debug("response", response.status));
conn.onError((error) => console.error(error.kind, error.message, error.status));

const greet = new GreetControllerClient(conn);

const greeting = await greet.greet("world"); // typed as Greeting in TS
```

STOMP works in the browser too — publish and subscribe over the shared connection, with typed
message callbacks generated from your `#[topics]` enum:

```js
const stompAuth = new StompConnectOptions();
stompAuth.setLogin("alice");
stompAuth.setPasscode("secret");
stompAuth.addHeader("tenant", "acme");
await conn.connectStompWithOptions("/ws/stomp", stompAuth); // ws:// derived from the base URL

const topics = new ChatTopicClient(conn);
const sub = await topics.subscribe_room("general", (msg /* : ChatMessage */) => {
  console.log(msg.text);
});

const chat = new ChatHandlerClient(conn);      // same socket
await chat.on_chat({ room: "general", sender: "me", text: "hi" });

sub.unsubscribe();
await conn.disconnectStomp();                  // closes the socket shared by every client
```

The `upwell` DI/config core is wasm-safe; only the server-hosting pieces (socket transports, file
watching, the serve loops) are native-only, so a wasm build with any feature set just compiles.

## Design principles

### User-owned runtime

Upwell never requires ownership of `main`. You remain free to configure logging before startup,
build custom Tokio runtimes, load environment variables, run startup validation, and integrate with
external tooling. Named hosts provide the standard generated runner, while their direct typestate
lifecycle and the lower-level `App::<Protocol>::builder(..)` API remain available as escape hatches.

Reserved bootstrap `default` values in a named application's `cli` block are emitted as real Clap
defaults and displayed in generated help. Generated bootstrap captures Clap's per-field
`ValueSource` before typed extraction, preserving the distinction between `DefaultValue` and
explicit `CommandLine` so environment and loaded configuration retain their documented precedence.

See the [named application migration guide](docs/named-application-migration.md) for the current
named-host migration and custom-main boundaries. The
[`app!` Rustdoc](https://docs.rs/upwell/latest/upwell/macro.app.html) is the authoritative
reference for the complete declaration grammar, generated lifecycle API, exact CLI behavior,
plugins, tooling, features, and errors.

### Convention-assisted discovery

Components, services, and `#[config]` types register themselves through generated metadata, but
everything discovered automatically can also be provided explicitly (e.g. binding a config type to a
path, or registering a component by value). Automatic registration is a convenience, not a rule.

### Magic must be inspectable

Generated infrastructure should never become invisible. The registry of components, their
dependency graph, services, RPC/route endpoints, and active transports is introspectable — printing
a built `app` shows the discovered surface.

### Metadata first

The macros primarily generate descriptors — component, service, RPC, config-binding, controller —
that runtime systems consume for execution, routing, validation, and client generation. This single
metadata model is what powers both the server and the generated (Rust and TypeScript) clients from
one source of truth.

## Non-goals

Upwell is not intended to replace Tokio or existing observability ecosystems, hide all runtime
decisions, become a distributed-systems platform, or require framework ownership of application
startup or a specific deployment model.

## Examples

* `examples/conditional` — conditional components switched at runtime: a config-gated
  `Authenticator` provider, live, reconstructed and state-carrying consumers, transition hooks,
  and rollback when a replacement fails (`cargo run -p upwell-example-conditional`).
* [`examples/daemon`](https://github.com/upwell-rs/upwell-rpc/tree/master/examples/daemon) in
  `upwell-rpc` — a complete RPC daemon: cross-module DI, merged config, and build-time DI-graph
  validation.
* [`examples/http`](https://github.com/upwell-rs/upwell-http/tree/master/examples/http) in
  `upwell-http` — a complete HTTP + WebSocket + STOMP app whose library also compiles to a wasm
  browser client (`wasm-pack build examples/http --target web`, run in that repository).

## License

MIT.
