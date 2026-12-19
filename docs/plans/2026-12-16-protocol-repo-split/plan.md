# Split the protocols out of the core (#519 and the moves-out crates)

**Branch:** test/core/519/test-protocol
**Issue:** #519

## Goal

Upwell 1.0 ships the framework core only (#515). The HTTP, RPC and jobs crates move to their own
repositories, `upwell-rs/upwell-http`, `upwell-rs/upwell-rpc` and `upwell-rs/upwell-jobs`, with
their git history. Afterwards the core no longer names, depends on or tests through any protocol.

This plan covers the first step of #515's order of work: decouple, move and delete. Moving the
HTTP crates does not change their code. Making `upwell-http` backend-agnostic, renaming its crates
and adding its conformance suite are a follow-up plan in that repository (see Follow-ups).

## Acceptance criteria

- `upwell` (the facade) and `upwell-macros` / `upwell-macros-core` build and test without any
  protocol crate. `cargo tree -p upwell --all-features -e normal,build` lists none of
  `upwell-rpc`, `upwell-rpc-macros`, `upwell-axum*`, `upwell-jobs*` or `upwell-transport`.
- The facade has no protocol features (`daemon`, `axum`, `jobs`, `ws`, `json-ws`, `stomp`,
  `multipart`, `openapi*`, `uuid`, `reqwest`, `hyper`, `tungstenite`, `wasm-ts`), no `?/`
  forwards to protocol crates, and no protocol scope re-exports: `upwell::Request` and
  `upwell::Connection` are gone.
- `macros-core` emits no protocol path. `upwell_daemon_path`, `upwell_client_path` and
  `Paths::upwell_daemon` are removed. Protocol macro crates root their own types at their own
  crate, and the `facade` features are gone.
- `upwell-client` stays in core and no longer depends on `upwell-transport`. The codec, stream
  codec and status types it uses live in `upwell-client`. The RPC wire stack (frames, wire
  protocol, Unix/TCP/memory/stream transports) leaves with RPC.
- Every integration test that checks a core behaviour (DI, scopes, hooks, seeds, config
  triggers, entry, registration) runs on a test protocol in `upwell-test-utils` instead of axum
  or RPC. Core keeps its scope and hook coverage.
- Tests about HTTP or RPC behaviour move to their protocol's repository.
- `upwell-rs/upwell-http` (`axum`, `axum-macros`, `axum-json-ws`, `axum-stomp`, `examples/http`,
  `docs/stomp.md`), `upwell-rs/upwell-rpc` (`rpc`, `rpc-macros`, `transport`,
  `examples/daemon`) and `upwell-rs/upwell-jobs` (`jobs`, `jobs-macros`, `examples/jobs`,
  `docs/jobs-development-guide.md`) exist. Each keeps the history of its paths, and its CI passes
  against core pinned to a `release/1.0.0` commit.
- Every new repository follows aquifer's extraction recipe. The changelog is hand-written in Keep
  a Changelog form, starting at `## [Unreleased]`. A release only adds the version heading, so
  commit messages never reach the changelog.
- After the move, this repository holds none of the moved crates, examples or tests, and CI,
  the justfile and the release and CodeRabbit config no longer name them.
- `just test` and `cargo clippy --workspace --all-targets --all-features` pass on every branch.

## Approach

**Order.** Core is decoupled first, while the protocol crates are still in the workspace, so the
compiler checks each step. Then the repositories are cut from a `release/1.0.0` commit that
already has the decoupled layout. Last, the crates are deleted here.

```text
 upwell stack (base release/1.0.0)              new repos (after T3 merges)
 1 test/core/519/test-protocol      T1          T4.1 upwell-http   ─┐
 2 refactor/client/519/codecs       T2          T4.2 upwell-rpc     ├─ cut at merged T3
 3 refactor/facade/519/no-protocols T3          T4.3 upwell-jobs   ─┘
 4 chore/core/519/remove-protocols  T5  ◄── after T4
```

**Test protocol (T1).** `tests/third_party_protocol.rs` already shows a protocol built only from
the public API. `upwell-test-utils` gains a `protocol` module, behind its existing `app`
feature, with:

- a `TestProtocol` that implements `ProtocolDefinition`;
- a session scope `TestConnection` and a request scope `TestRequest`, with the same ranks and
  parents RPC uses today, so the ported tests keep their meaning;
- a driver that opens a connection and dispatches a call inside a fresh request scope, with
  seeds.

The protocol depends on `upwell-app`, `upwell-di` and `upwell-core`, never on the `upwell` facade.
Through a dev-dependency cycle the facade would compile twice, and its types would not unify.

**Client and transport (T2).** `codec.rs`, `stream_codec.rs` and `status.rs`, with their tests,
move from `upwell-transport` into `upwell-client`. `upwell-transport` depends on `upwell-client`
and re-exports them, so RPC keeps compiling unchanged. Where `upwell-client` needs a transport
failure (today it uses `upwell_transport::Error`), it gets its own minimal error type, and
`upwell-transport` adds a `From` conversion. `upwell-axum` imports codecs from `upwell-client`.
The codec traits move again later, to the `upwell-utils` format core (#515, step 2). That move is
not part of this plan.

**Decoupling (T3).** Each protocol macro crate already picks its roots through `Paths` (for
example `axum_paths` in `crates/axum-macros/src/lib.rs:40`). Once the `facade` branch is
deleted, its own crate is the only root it can pick. Generated code keeps naming core items
through `::upwell`, so users still depend on the facade, plus the protocol crate directly. The
protocol-specific facade tests and the trybuild cases under `tests/ui` move into their crate's
`tests/` (still in this workspace) and switch from `upwell::daemon::…` / `upwell::axum::…` to
`upwell_rpc::…` / `upwell_axum::…`. The three examples depend on their protocol crates directly.

**Cutting the repositories (T4).** Each cut follows aquifer's recipe (`upwell-rs/aquifer@f431e52`):

- `git filter-repo` keeps the crate's current paths and its earlier paths, found with
  `git log --follow --name-status`. Issue references in commit messages are rewritten from
  `#N` to `upwell-rs/upwell#N`.
- One scaffold commit adds the workspace manifest, `.gitignore`, `.config/nextest.toml`,
  `justfile`, `mise.toml`, a CI workflow (fmt, clippy, nextest, doctests), `CLAUDE.md` /
  `AGENTS.md` adapted from this repository's, the licence, a README, and the changelog. Its
  message names the cut commit, as aquifer's does.
- Core crates become git dependencies pinned to the cut commit on `release/1.0.0`, until
  `1.0.0-pre.1` is published. #530 already allows pre-release versions.
- The crate names stay. Versions continue from the published `0.20.0` (next: `0.21.0`). Each
  repository sets `publish = false` until core `1.0.0-pre.1` is out.
- `release-plz.toml` copies aquifer's. One package owns the tag and the changelog
  (`changelog_update = true` only there), and `[changelog] body` contains only the version
  heading. The release workflow is `retrokiller543/release-flow`.

Creating each GitHub repository and pushing its first history is outward-facing. The lead asks
before each one. No pull request is possible for a repository's first commit.

**Deleting (T5).** This PR only deletes, so the 500–1000 line guideline does not apply to it. It
also removes the protocol entries from the workspace `[workspace.dependencies]`, the
protocol-only workspace dependencies (axum, utoipa*, reqwest, hyper*, tungstenite*, stomp-parser,
tsify, web-sys, …), `justfile` recipes, CI jobs, `coderabbit-routing.yaml` paths and docs that
describe the facade features.

**Compatibility.** These are deliberate breaking changes for 0.20 users: features and re-exports
disappear from the facade, and users depend on the protocol crates directly. The changelog entry
on T3 names each removed feature and what to depend on instead.

## Rules check

- `CLAUDE.md: test layout`: the test protocol keeps its tests in `protocol/tests.rs`. Moved tests
  keep their file-per-module layout.
- `CLAUDE.md: fmt / clippy`: every branch passes `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets --all-features`. Each new repository's CI runs the
  same checks.
- `CLAUDE.md: standard tests`: the done-when commands use `just test`. No retries are added.
- `CLAUDE.md: code organization (~400 lines)`: `protocol/` is a directory module, with the
  driver, scopes and definition in separate files. `src/lib.rs` shrinks.
- `CLAUDE.md: branch names`: `<type>/<module>/519/<feature>`. `CLAUDE.md: PR ownership`: the
  owner merges, and agents never merge.
- `pr-size.md`: T1 is mostly tests, which don't count. T2 and T3 are each under about 1000
  code lines. T5 only deletes. Each PR body states its code-line count.
- `github-stacks.md`: the four upwell PRs are one `gh stack`. Each new repository's first
  history goes in without a PR, so it is not stacked.
- `RUST-*` public API and semver: the removals are documented as breaking in the changelog
  (T3), and the commit uses `refactor!:`.
- `RUST-*` dependencies: git dependencies are pinned to a commit (`rev`), never to a moving
  branch.
- `GENERAL-*` testing: core behaviour keeps a test after the move. T1's done-when checks this by
  coverage list, not just by "the tests pass".

## Stacks

- **Stack 1**: base `release/1.0.0`
  1. `test/core/519/test-protocol`: T1
  2. `refactor/client/519/codecs`: T2
  3. `refactor/facade/519/no-protocols`: T3
  4. `chore/core/519/remove-protocols`: T5
- **No branch**: T4

## Files to touch

- `crates/test-utils/Cargo.toml`, `crates/test-utils/src/lib.rs`, `crates/test-utils/src/protocol/` (new)
- Core-behaviour tests, ported: `tests/scopes*.rs`, `tests/scope_*.rs`, `tests/scoped_access.rs`,
  `tests/scoped_access_planned.rs`, `tests/multi_scope_*.rs`, `tests/hook_*.rs`, `tests/factory.rs`,
  `tests/provider_primitives.rs`, `tests/builtins.rs`, `tests/deprecated_aliases.rs`,
  `tests/entry_*.rs`, `tests/type_registration.rs`, `tests/context_seeds.rs`,
  `tests/config_triggers.rs`, `tests/common/`, `tests/config_reload_hardening/`, `tests/request_seeds/`,
  `tests/session_parents/`, `tests/user_scopes/`, `tests/scope_end_hook/`, `tests/allocation_contracts/`,
  core cases in `tests/ui/`
- Protocol tests, moved in T3: `tests/axum_middleware.rs`, `tests/invocation_context_http.rs`,
  `tests/invocation_context_rpc.rs`, `tests/middleware.rs`, `tests/rpc_hardening.rs`,
  `tests/status_codes.rs`, `tests/streaming.rs`, `tests/client.rs`, `tests/scoped_access_ws.rs`,
  `tests/scoped_access_rpc.rs`, `tests/scope_end_hook_http.rs`, `tests/scopes_eager_http.rs`,
  `tests/allocation_contracts/http.rs`, protocol cases in `tests/ui/`
- `crates/client/`, `crates/transport/` (T2); codec imports in `crates/axum/src/**`
- `Cargo.toml`, `src/lib.rs`, `README.md` (T3)
- `crates/macros-core/src/paths.rs`, `crates/macros-core/src/client.rs` (doc comments)
- `crates/{rpc,rpc-macros,axum,axum-macros,jobs,jobs-macros}/Cargo.toml` and their `src/lib.rs`
  path defaults
- `examples/{http,daemon,jobs}/Cargo.toml`
- `CHANGELOG.md`
- T5: deletes `crates/{axum,axum-macros,axum-json-ws,axum-stomp,rpc,rpc-macros,transport,jobs,jobs-macros}`,
  `examples/{http,daemon,jobs}`, `docs/stomp.md`, `docs/jobs-development-guide.md`; edits
  `Cargo.toml`, `justfile`, `.github/workflows/*.yaml`, `Cargo.lock`

## Open questions

None

## Tasks

- [x] **T1 — Test protocol in upwell-test-utils; core tests run on it** — tier: senior;
  done when: `just test` passes, and
  `grep -rlE 'upwell::(daemon|axum|jobs)|upwell_(rpc|axum|jobs)' <ported files>` prints nothing
  - [x] **T1.1 — `upwell_test_utils::protocol` and three proof ports** — tier: senior
    (designs a protocol runtime against the scopes API: request and session scopes, seeds,
    eager and planned scopes, scope-end hooks, reload); files: `crates/test-utils/**`,
    `tests/common/`, `tests/scopes.rs`, `tests/hook_lifecycle.rs`, `tests/request_seeds/`;
    copy: `tests/third_party_protocol.rs`; depends on the app and DI crates only, never the
    `upwell` facade; done when: those three test targets pass on the test protocol and
    `cargo test -p upwell-test-utils --features app` passes
  - [x] **T1.2 — Port the scope tests** — tier: standard; depends on: T1.1; files:
    `tests/scopes_eager.rs`, `tests/scopes_on_demand.rs`, `tests/scopes_reload.rs`,
    `tests/scopes_strict.rs`, `tests/scope_capture.rs`, `tests/scoped_access.rs`,
    `tests/scoped_access_planned.rs`, `tests/scope_end_hook/`; keep every assertion, and
    swap only the protocol vehicle; done when: `cargo nextest run -p upwell --test '<each>'`
    passes for each file
  - [x] **T1.3 — Port the multi-scope, session and seed tests** — tier: standard;
    depends on: T1.1; files: `tests/multi_scope_*.rs`, `tests/session_parents/`,
    `tests/user_scopes/`, `tests/context_seeds.rs`; done when: each target passes
  - [x] **T1.4 — Port the DI, hook, entry and config tests** — tier: standard;
    depends on: T1.1; files: `tests/hook_abort.rs`, `tests/factory.rs`,
    `tests/provider_primitives.rs`, `tests/builtins.rs`, `tests/deprecated_aliases.rs`,
    `tests/entry_keys.rs`, `tests/entry_macro.rs`, `tests/type_registration.rs`,
    `tests/config_triggers.rs`, `tests/config_reload_hardening/`,
    `tests/allocation_contracts/` except `http.rs`; done when: each target passes
  - [x] **T1.5 — Split the trybuild cases** — tier: standard; depends on: T1.1; files:
    `tests/ui.rs`, `tests/ui/**`; port core cases to the test protocol and regenerate their
    `.stderr`, and list the protocol cases for T3 to move; done when: `cargo nextest run -p upwell --test ui` passes
- [x] **T2 — Codec, stream codec and status types move into upwell-client** — tier: standard;
  depends on: T1; files: `crates/client/**`, `crates/transport/**`, codec imports in
  `crates/axum/src/**`, `src/lib.rs` (re-export source only); done when:
  `cargo tree -p upwell-client -e normal` lists no `upwell-transport`, `just test` and the CI clippy
  pass
- [x] **T3 — Facade and macros decoupled from protocol crates** — tier: standard;
  depends on: T2; done when: the `cargo tree` criterion holds, `cargo build -p upwell --all-features`
  and `cargo build -p upwell --no-default-features` pass, and `just test` and the CI clippy pass
  - [x] **T3.1 — Drop the dead protocol paths from macros-core** — tier: junior; files:
    `crates/macros-core/src/paths.rs`, `crates/macros-core/src/paths/tests.rs`,
    `crates/macros-core/src/client.rs`; remove `upwell_daemon_path`, `upwell_client_path`
    and `Paths::upwell_daemon` (they have no callers: `grep -rn` across `crates/` confirms it),
    and reword the doc comments that cite `::upwell::daemon` to name "a protocol crate"; done when:
    `cargo nextest run -p upwell-macros-core` passes and `grep -rn 'upwell::daemon' crates/macros-core` prints nothing
  - [x] **T3.2 — Protocol crates stand alone** — tier: standard; files:
    `crates/{rpc,rpc-macros,axum,axum-macros,jobs,jobs-macros}/Cargo.toml` and their
    `src/lib.rs` path defaults (`axum_paths` and its RPC and jobs equivalents), the protocol tests
    listed under Files to touch and the T1.5 list, moved into `crates/<protocol>/tests/`,
    `examples/{http,daemon,jobs}/**`; remove each `facade` feature and default the plugin root to
    the crate itself; done when: `cargo nextest run -p upwell-rpc -p upwell-axum -p upwell-jobs`
    and each example build pass
  - [x] **T3.3 — Facade without protocols** — tier: standard; depends on: T3.2; files:
    `Cargo.toml` (root package features and deps only), `src/lib.rs`, `README.md`,
    `CHANGELOG.md`; remove the features and re-exports listed in the acceptance criteria, and
    write a breaking-change changelog entry that names each removed feature with its replacement
    dependency; done when: the T3 done-when holds
- [ ] **T4 — Seed upwell-http, upwell-rpc and upwell-jobs** — tier: standard; depends on: T3
  merged into `release/1.0.0`; done when: each repository's CI passes on its first push
  - [ ] **T4.1 — upwell-http** — tier: standard; work in
    `/tmp/claude-1000/s/674947347031/scratchpad/split/upwell-http` (a fresh clone); paths:
    `crates/axum`, `crates/axum-macros`, `crates/axum-json-ws`, `crates/axum-stomp`,
    `examples/http`, `docs/stomp.md` plus their earlier names; scaffold as in the Approach, with
    aquifer's `f431e52` as the model; done when: `just test` and clippy pass in the clone, and the
    lead has pushed after the user's yes
  - [ ] **T4.2 — upwell-rpc** — tier: standard; scratch clone `…/split/upwell-rpc`; paths:
    `crates/rpc`, `crates/rpc-macros`, `crates/transport`, `examples/daemon` plus earlier names;
    done when: as T4.1
  - [ ] **T4.3 — upwell-jobs** — tier: standard; scratch clone `…/split/upwell-jobs`; paths:
    `crates/jobs`, `crates/jobs-macros`, `examples/jobs`, `docs/jobs-development-guide.md`
    plus earlier names; done when: as T4.1
- [ ] **T5 — Remove the moved crates from this repository** — tier: standard; depends on: T4;
  files: listed under Files to touch (T5); done when: `just test`, the CI clippy and
  `cargo deny check` pass, and `grep -rnE 'upwell-(axum|rpc|jobs|transport)'` across `Cargo.toml`,
  `justfile` and `.github/` prints nothing
- [ ] **Review** — `workflow:review` passes on each branch

## Follow-ups (not in this plan)

- **upwell-http, backend-agnostic, with a strict conformance suite** (re-scoped #223, in
  `upwell-rs/upwell-http`): this introduces `upwell-http` (neutral) and `upwell-http-axum`
  (backend) in a single rename. The conformance suite is a test kit that every backend must pass.
- **Generate clients as files** (a new issue): emit generated clients under
  `target/upwell/client/*.rs` for the user to `include!` or put in their own crate, instead of
  expanding them in place. This removes the wasm `cfg` gymnastics from server crates.
- **Transfer the `moves-out` issues** to their new repositories (`gh issue transfer`). The lead
  asks first.
- **Update downstream references** in `upwell-docs` and the `upwell-template-*` repositories so
  they point at the new crates.

## Deviations

- **T3.2 + T3.3 (user, 2026-12-16):** built as one unit. Deleting the protocol crates' `facade`
  features breaks the root manifest's `upwell-*/facade` forwards, and the user expects both sides
  to go in the same step. Decisions: the `axum` and `daemon` preludes move to
  `upwell_axum::prelude` / `upwell_rpc::prelude`, and protocol crates take the facade as a
  dev-dependency (no cycle once its protocol features are gone).
- **T1.1:** the facade's dev-dependency on `upwell-test-utils` now enables `features = ["app"]`
  (the workspace entry turns default features off).
- **T1.1:** `tests/request_seeds/` lost its HTTP-only checks: the 200/500/404 statuses and
  `assert_empty_body`, which checks the empty body of a 500 rejection. The seed-ordering
  semantics are still asserted on the test protocol. T3.2 must carry the original axum version
  (`git show 03b144f:tests/request_seeds/`) into `crates/axum/tests/request_seeds/`, so that
  HTTP behaviour keeps its coverage.
- **T1.1:** `TestCall::open()` does not bind the scope into an outer invocation context.
  Tests that read `Current<T>` while the scope opens use `call` / `run`, which enter the
  context. Since review fix f235394, a deferred container opened inside `TestCall::enter` does
  bind into that context (through `EntryScope::establish`).
- **T1 review fix (f235394, rows F3/F4):** the test protocol needed two additions to
  `upwell-app`'s `ScopeBuilder`: the public `open_when_needed_bound` (defer an entry
  that plans nothing; otherwise bind the seed only when the opening reads it) and the
  `#[doc(hidden)]` `try_run_as(target, work)` (`try_run` with a protocol's own invocation
  target). `open_when_needed` moved with them into `opener/when_needed.rs`. Both are additive
  and protocol-neutral; the user approved both (Q13) and asked for the shorter name. `TestCall` now holds an
  `EntryScope` as RPC does and gained `begin()`. Noticed: HTTP (`crates/axum/src/request_scope.rs`)
  opens on first use through `open_with_bound_seed`, not `open_when_needed`, so an HTTP request
  that injects only a singleton may still open a container. Follow-up, part of the
  backend-agnostic upwell-http work (and listed in the deferred-findings issue of #519): check
  whether such an HTTP request opens a container; if it does, switch `request_scope.rs` to
  `open_when_needed_bound` and add the contract to `allocation_contracts/http.rs`.
- **T2 (14c6f4e):** `upwell-client` has its own `TransportError` (`Closed`, `Io`,
  `Serialization`); `upwell-transport` converts into it, and every other transport error becomes
  `Io(io::Error::other(message))`. `ClientError::Transport` now holds `TransportError`, a breaking
  change that T3.3's CHANGELOG entry must name. `upwell-client` became a non-optional dependency
  of `upwell-axum`, `upwell-axum-json-ws` and `upwell-axum-stomp`, since their server code uses
  the codecs. `src/lib.rs` needed no change (it re-exports through `upwell_transport`).
- **T2 review fix (530802a, rows F3–F9, F20–F25):** `TransportError` and `ClientError` are
  `#[non_exhaustive]` and `#[must_use]`; `TransportError::Other` keeps the source error and
  `TransportError::other(..)` builds it. Every `upwell_transport::Error` variant maps explicitly:
  timeouts become `Io` with kind `TimedOut`, the rest `Other`, so callers can downcast. The
  hyper, reqwest, tungstenite and STOMP clients keep their error sources the same way. F24: the
  user confirmed every change here ships as breaking; the `upwell_transport` re-exports of the
  moved types stay, undeprecated. F22: `thiserror` comes from the workspace dependencies.
- **T1.3:** dropped the axum-only tests and checks from `tests/session_parents/`:
  - `routing.rs::without_a_parent_layer_a_request_parent_is_ignored`;
  - `routing.rs::a_request_no_route_matches_never_reaches_a_parent_layer`;
  - the 200-status check in the `get` helper.
  
  The "opens at once vs. lazily" part of `generations.rs` comes from HTTP entry opening, so only
  its read outcome is covered on the test protocol. T3.2 must carry the original axum suite into
  `crates/axum/tests/session_parents/` (`git show df84962:tests/session_parents/`).
- **T1.2:** `scopes_strict`, `scoped_access` and `scoped_access_planned` were axum-only before
  the port. They lost their HTTP checks: the status codes, the empty error body, the JSON
  encoding and the `x-seen` header. The strict-mode and planning semantics are kept, as
  `is_ok`/`is_err` and returned values. T3.2 must carry the axum originals into
  `crates/axum/tests/` (`git show 8f819ab:tests/{scopes_strict,scoped_access,scoped_access_planned}.rs`).
- **T1.4 (`deprecated_aliases.rs`):** the file stays unported. It tests the facade aliases
  `upwell::daemon::{Daemon, DaemonBuilder}` in `src/daemon.rs`, which are marked "removed in
  1.0.0". Decision: T3.3 deletes them together with the facade's `daemon` module.
- **T1.4 (`entry_keys.rs`):** the RPC owner prefix (`rpc/calc_service.*`) became core
  `#[entry]` keys (`app/*`). The unit test `owner_ids_normalize_each_part` still covers owner
  normalization. T3.2 carries the original into `crates/rpc/tests/`.
- **T1.4 (`type_registration.rs`):** its RPC `.service::<T>()`/`ServiceRpcs` path was replaced by
  the neutral `.component`/`.entry` path, and T3.2 carries the original into
  `crates/rpc/tests/`.
- **T1.4 (`allocation_contracts`):** `ws.rs` was renamed to `request.rs` and runs on the test
  protocol. `mod http` is gated on `feature = "axum"` until T3.2 moves it. The per-message
  WebSocket allocation contracts of the old `ws.rs` are no longer measured in the core: T3.2
  must carry the original (`git show 8f819ab:tests/allocation_contracts/ws.rs`) into
  `crates/axum/tests/allocation_contracts/` next to `http.rs` (review row F19).
- **T1 verification:** fmt and the CI clippy are clean. The workspace nextest run gave 2130 of
  2131 passing. The one failure, `cargo-upwell::completions fish_registration_…`, also fails on
  an unmodified `release/1.0.0` checkout with the local fish 4.9.3, so it comes from the
  environment and is not caused by this change.
- **Noticed:** the justfile pins `cargo-nextest 0.9.150`, while 0.9.152 is installed locally, so
  `just test` fails its version check on this machine. Implementers run the equivalent
  `cargo nextest run` commands. This is not changed in this plan.
