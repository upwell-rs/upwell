# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Removed (breaking)

- **The `upwell` facade no longer contains any protocol.** Depend on the protocol crate next to
  `upwell` instead. Every protocol macro roots its own types at its own crate and core types at
  `::upwell`, so both crates are direct dependencies:

  | Removed facade feature | Depend on instead |
  |---|---|
  | `daemon` | `upwell-rpc` |
  | `axum`, `multipart`, `uuid`, `openapi`, `openapi-swagger-ui`, `openapi-redoc`, `openapi-rapidoc`, `openapi-scalar`, `wasm-ts` | `upwell-axum` with the feature of the same name |
  | `ws` | `upwell-axum` with `ws` |
  | `json-ws` | `upwell-axum-json-ws` |
  | `stomp` | `upwell-axum-stomp` |
  | `jobs` | `upwell-jobs` |
  | `reqwest`, `hyper`, `tungstenite`, `client` | the same feature on `upwell-axum` (and `upwell-rpc`, `upwell-axum-json-ws`, `upwell-axum-stomp` for `client`/`tungstenite`) |

  The `?/` forwards from `cli`, `tooling`, `di-check`, `yaml`, `tracing-subscriber`, `watch` and
  `hybrid-registry` to the protocol crates are gone too: enable those features on the protocol
  crate as well.
- The facade modules `upwell::daemon`, `upwell::axum`, `upwell::jobs` and `upwell::transport`
  are removed; use `upwell_rpc`, `upwell_axum` (and `upwell_axum_json_ws`, `upwell_axum_stomp`),
  `upwell_jobs` and `upwell_rpc::transport`.
- `upwell::scope::{Request, Connection}` (the RPC scopes) are removed; use
  `upwell_rpc::scope::{Request, Connection}`. The transport re-exports at the facade root
  (`Transport`, `TcpTransport`, `Connection` (the transport trait), `MemoryClient`, `CallResult`,
  `PeerInfo`, ...) are removed too; use `upwell_rpc::transport`. `upwell::{StatusCode,
  PredefinedCode, Flags, StreamEncode, StreamDecode, ...}` stay.
- `upwell::axum::stomp_client::*` is now `upwell_axum_stomp::{StompStatus, StompClientTransport,
  StompConnectOptions}`.
- The protocol crates' DI-check `Provided` impls (`RequestMeta`, the websocket metas, `TopicBus`,
  `Publisher`, `JobScheduler`, `StompPrincipal`, `StompHeaders`, `StompSession`, `PeerInfo`) are now
  unconditional, so no `di-check` feature needs enabling on protocol crates for the facade's
  default `di-check`.
- The deprecated `upwell::daemon::{Daemon, DaemonBuilder}` aliases are removed.
- The `facade` features of `upwell-rpc`, `upwell-axum`, `upwell-jobs` and their macro crates are
  removed.

### Changed (breaking)

- The prelude modules moved with their protocol: `upwell::daemon::prelude` is now
  `upwell_rpc::prelude`, and `upwell::axum::prelude` is now `upwell_axum::prelude`. Its JSON
  WebSocket and STOMP items are in `upwell_axum_json_ws::prelude` (`JsonWs`) and
  `upwell_axum_stomp::prelude` (`Stomp`, `StompSession`, `Publisher`, `Topic`, `topics`, ...).
- The codecs, stream codecs and status types now live in `upwell-client`, which no longer
  depends on `upwell-transport`; `upwell-transport` re-exports them.
- `upwell_client::ClientError` is `#[non_exhaustive]`, and `ClientError::Transport` now holds
  `upwell_client::TransportError` (a `#[non_exhaustive]` enum) instead of
  `upwell_transport::Error`.

## 0.20.0 - 2026-07-22

### Added

- *(di)* dual linkme/inventory registration backend for factories & hooks

## 0.19.0 - 2026-07-21

### Added

- *(di)* add provider ordering and deferred primitives

### Fixed

- *(di)* make deferred candidate selection scope-aware
- *(di)* wait for complete local provider sets before fallback
- *(di)* select scope-local providers in build ordering
- *(di)* select providers before computing build-order waits
- *(di)* resolve transient dependencies from the building scope
- *(di)* resolve review findings in provider primitives
- *(di)* hydrate deferred dependencies after build

## 0.18.0 - 2026-07-19

### Added

- *(axum)* make WebSocket protocols portable ([#105](https://github.com/upwell-rs/upwell/pull/105))

## 0.17.2 - 2026-07-18

### Removed

- removed locked ci flag

## 0.17.1 - 2026-07-17

### Other

- *(benchmarks)* report retained footprint and pure-DI (empty) graphs
- *(benchmarks)* expand suite across DI, config, RPC, serde, and WS

## 0.17.0 - 2026-07-17

### Fixed

- *(rpc)* close cancellation and write-failure gaps
- harden RPC transport resource handling

## 0.16.0 - 2026-07-17

### Fixed

- *(runtime)* harden lifecycle, reloads, and filesystem safety ([#85](https://github.com/upwell-rs/upwell/pull/85))

## 0.14.2 - 2026-07-17

### Other

- *(di)* harden hot paths and add controlled benchmarks

## 0.14.0 - 2026-07-17

### Added

- *(axum)* [**breaking**] DI-native STOMP auth + protocol-generic WS topics with per-message request/response ([#76](https://github.com/upwell-rs/upwell/pull/76))

## 0.13.0 - 2026-07-12

### Added

- *(axum)* add config, STOMP auth, and client interceptors

### Fixed

- *(axum)* restore wasm client feature builds

## 0.12.0 - 2026-07-08

### Added

- *(jobs)* observable, controllable job scheduler
- *(jobs)* implement job scheduling with interval and cron support

### Other

- *(jobs)* expand the jobs example for the new capabilities

## 0.11.1 - 2026-07-07

### Added

- *(axum)* enhance multipart upload support with JS File/Blob integration

## 0.11.0 - 2026-07-07

### Added

- *(axum)* drop custom guards from client codegen; add query/raw/multipart bodies + per-call & transport headers

## 0.10.0 - 2026-07-03

### Added

- *(axum)* STOMP subscribe/send wasm clients over a shared Connection
- Made the framework compile to wasm and be able to generate wasm rest clients for axum.

### Other

- bring the README up to date
- address PR #55 review — daemon default-feature doc + Dto intent

## 0.9.1 - 2026-07-02

### Other

- added a way for rest handlers to publish stomp topics

## 0.9.0 - 2026-07-02

### Added

- *(axum)* DI-backed middleware registration + RequestMeta request-scope seed

## 0.8.0 - 2026-07-02

### Added

- *(axum/ws/stomp)* templated topic destinations + cross-cutting uuid integration
- *(axum)* typed STOMP client codegen + end-to-end example
- *(axum/ws)* generalize WebsocketProtocol vocabulary for pluggable framing

### Fixed

- address PR #49 review findings

### Other

- cargo fmt + require fmt/clippy gates before PR
- *(axum)* move test modules into their own files; document the rule
- *(stomp)* add docs/stomp.md tracking v1 scope and deferred features
- *(deps)* add arc-swap dependency to Cargo.lock
- add bug/security/performance hunter workflow

## 0.7.0 - 2026-06-30

### Other

- Feature/protocol agnostic ([#20](https://github.com/upwell-rs/upwell/pull/20))

## 0.6.0 - 2026-06-26

### Other

- Config hot-reloading: Live/Dep, mutable Cfg, two-phase reload, hooks, and triggers ([#14](https://github.com/upwell-rs/upwell/pull/14))

## 0.5.0 - 2026-06-25

### Other

- manager owns the config registry and seeds all defaults (fixes cross-path default references) ([#12](https://github.com/upwell-rs/upwell/pull/12))

## 0.4.0 - 2026-06-25

### Other

- directory-namespace ergonomics + tagged-enum defaults ([#10](https://github.com/upwell-rs/upwell/pull/10))

## 0.3.0 - 2026-06-25

### Added

- *(config)* select a default enum variant with #[default] ([#8](https://github.com/upwell-rs/upwell/pull/8))

## 0.2.0 - 2026-06-25

### Other

- directory namespace, templated field defaults, enum support, app errors & unified logging ([#6](https://github.com/upwell-rs/upwell/pull/6))

## 0.1.1 - 2026-06-24

### Other

- release v0.1.0

## 0.1.0 - 2026-06-24

### Added

- *(macros)* factory = path, default_factory = false; sunset #[derive(Component)]
- *(core)* Factory construction traits + #[methods]; #[init] unified onto them
- *(core)* per-type factory slices; factories own their dependencies
- *(macros)* replace #[derive(ConfigProperties)] with #[config] attribute
- *(core)* per-service RPC slices; services own their RPC surface
- *(core)* type→descriptor connection and by-type registration
- *(core)* tower-based middleware, guards, and a global error handler

### Fixed

- fixed formating and fixed macro paths

### Other

- formatted code
- add PR checks workflow and wire release-plz token
- add crate metadata and internal dep versions for publishing
- *(todo)* record splitting core into smaller crates ([#23](https://github.com/upwell-rs/upwell/pull/23))
- *(todo)* mark factory/manual macro unification ([#12](https://github.com/upwell-rs/upwell/pull/12)) complete
- *(todo)* record object-safe DescriptorRuntime for runtime introspection
- *(todo)* mark builtins ([#10](https://github.com/upwell-rs/upwell/pull/10)) and middleware ([#11](https://github.com/upwell-rs/upwell/pull/11)) complete
- Merge branch 'feat/11-middleware' into feat/builtins-middleware
- added new task
- marked task as complete
- renamed the project to upwell
- added commit rule to AGENTS.md
- kek
- Add .env.example and mise.toml for personal git identity configuration
- Add configuration system and application directories
- Optimize child scope allocation by reusing parent for empty scopes and conditionally seeding connection scope with PeerInfo
- Implement scoped dependencies with connection, request, and transient scopes
- Add support for streaming with custom codecs and enhance client call handling
- Add daemon! assembly macro, Wired graph check, and #[injectable] traits
- Add compile-time DI checking via Provide trait bounds (di-check feature)
- Add example daemon crate and extend build-time validation (v2)
- Add overseer-analyze: build-time DI validation (v1)
- Add dyn-trait providers, qualifiers, collections, and by-value injection
- Refactor dependency management to use `linkme` for component registration and enhance dynamic dependency handling
- Add client SDK generation support and enhance error handling
- Update TODO with additional considerations for client SDK generation
- Implement structured status codes for RPC error responses
- Reorder TODO by dependencies and value
- Mark streaming and Responder migration done in TODO
- Add streaming Echo service and interactive client to the example
- Infer streaming OperationKind from the #[rpc] signature
- Add streaming RPCs and Responder return-path migration
- Enhance DaemonBuilder with service registration and refactor component handling
- Remove unused HashMap import from example.rs
- Add #[component] macro for system-constructed components and enhance field injection
- Implement Component metadata trait and refactor component registration
- Add support for RPC groups and enhance component resolution logic
- Add support for manual component registration and validation in the daemon
- Add overseer-macros crate and implement service and rpc procedural macros
- Add typed parameter extraction and connection-scoped state management
- Cleaned up the protocol layer
- Added rough transport and protocol impl
- Add tokio dependency and implement component lifecycle management
- Fixed formatting
- Added basic core types and registry
- added core crate
- planned 001
- Added basic rust structure
- added docs
- init
- init
- Initial commit from Specify template

### Removed

- removed test commit
