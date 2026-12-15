# Small correctness fixes for 1.0.0

**Branch:** fix/di/502/deferred-cycles
**Issue:** #335, #352, #402, #526, #527

## Goal

Fix five small bugs before the larger 1.0.0 work. No performance work, no new features.

| Issue | What goes wrong today |
|---|---|
| #526 | A component whose factory asks a `Lazy` for a component that needs the first one waits for itself forever |
| #527 | Nobody has decided whether an optional live dependency may be updated in place on reload, and no test covers it |
| #335 | Setting the version to `1.0.0-rc.1` stops `upwell-tooling-schema` from compiling, so no pre-release can ship |
| #352 | `app!` only compiles if the user adds `clap` to their own `Cargo.toml` |
| #402 | `upwell-config` does not compile without its `toml` feature |

Left out on purpose:

- #458 needs a decision on whether a late-read `Dep<T>` follows or stays on the old instance, and is not on the 1.0.0 milestone.
- #494 changes the core dependency descriptor, so it deserves its own plan.
- #471 and #470 are larger audits.
- #465 was already fixed by #411 and is closed.

## Acceptance criteria

- A factory that waits on its own unfinished construction gets a typed error naming the components in the cycle, and never hangs. A test proves it under a timeout.
- Two tasks that each build one half of such a cycle do not hang either, with a test.
- What the synchronous `ScopeContainer::get` returns while a deferred cycle is still being built is documented and tested.
- The planner's handling of optional live dependencies is documented where it is decided, with a test.
- `upwell-tooling-schema` compiles and passes its tests with the package version set to `1.0.0-rc.1`.
- Compatible tooling documents are accepted and incompatible ones rejected with the existing `IncompatibleSchema` error. Tests cover pre-release versions, build metadata, a later minor and the next major.
- `examples/http` compiles without a `clap` dependency.
- `upwell-config` compiles without warnings with `--no-default-features`, alone and with each of `yaml`, `di-check` and `watch`. CI checks this.

## Approach

### #526: cycles through `Lazy`

`Lazy::get()` only reads its cache and cannot block. The hang is in `Lazy::get_or_create()` and `create()`: they call `ScopeContainer::extract`, which reaches `SlotStore::build_later`, which waits on a `tokio::sync::OnceCell` that the waiting factory itself has to fill.

- Detect the cycle before waiting, and return a new `Error` variant that names the components on the path.
- For one task, a task-local chain of the slots being built is enough. `context/invocation_context.rs` already uses `tokio::task_local!` in this crate.
- Two tasks can hang the same way when both halves depend on each other through `Lazy`: each holds one cell and waits for the other. A per-task chain does not see that, so the design must cover it, for example by recording in the store who waits for whom.
- Ordinary waiting must keep working: a second task that resolves a slot another task is building still waits and gets the instance.
- Cost stays on the on-demand build path. Reading built slots is unchanged, and no limit in the allocation or memory contract tests is raised.
- Work a factory moves to another task with `tokio::spawn` and then awaits does not inherit the chain. Document that limit.

`ScopeContainer::get` does not block: it returns what is built. A component read that way during a cycle's construction can hold a `Deferred` whose target is not there yet, and `Deferred::get` then panics with a message naming the type, while `try_get` returns `None`. Keep that, document it on `get` with a pointer to `resolve`, and test it.

### #527: optional live dependencies on reload

Keep the current behaviour. The consumer is rebuilt instead of updated in place, which is always correct: going from absent to present, or back, cannot be done by swapping a cell. No built-in handle creates such a dependency either, since `Option<Arc<T>>` is a snapshot and `Option<Dep<T>>` cannot be injected. Only a custom `FromContainer` can. Document the reason and add a test.

### #335: schema version

The schema gets its own version, starting at `1.0.0`, no longer derived from the package version (see Open questions). It moves to a new module `version.rs`, and `parse_package_version` is deleted.

- The accepted range is `>=1.0.0, <2.0.0`, with the lower bound in its own constant. A later minor therefore does not reject documents from an earlier one.
- Policy, written in the module doc: an additive optional field raises the minor; anything else raises the major. This applies from the first published build, pre-releases included. #363 follows this policy.
- Tools released with 0.20 reject the new documents with the existing error, and new tools reject 0.20 documents.
- Renderer manifests that name `^0.20` have to say `^1.0`. The example catalog is updated here.
- The exact framework version check in `cargo-upwell` stays as it is. It belongs to #336.

### #352: `app!` without a direct `clap`

Generated code names `::clap`. Clap's derives also emit plain `clap::…` paths, so changing our own paths is not enough. Next to the generated types, emit a hidden module that re-exports clap, and import it with a glob:

```rust
#[doc(hidden)]
mod __host_clap {
    #[allow(unused_imports)]
    pub use ::upwell::clap;
}

#[allow(unused_imports)]
use __host_clap::*;
```

I tried this in a throwaway crate, with a `macro_rules!` standing in for `app!`. It compiles with and without the user's own `clap`, with two apps in one module, and when the user already wrote `use upwell::clap;`. A direct `use ::upwell::clap;` fails in the last two cases.

Removing `clap` from `examples/http`, which never names it, makes the normal workspace build the regression test.

### #402: `toml` feature

Gate `Toml` and the TOML parser in `Dynamic` with `#[cfg(feature = "toml")]`, as `Yaml` already is. The default of `ConfigManager` is `Dynamic`, not `Toml` as the issue says, so nothing else has to change and no user is affected. With no format enabled, `from_str` returns `ConfigError::UnsupportedFormat` instead of panicking. The format types move out of `source.rs` (about 750 lines) into their own module.

### Delivery

Two independent pull requests, both into `release/1.0.0`. The second groups three small unrelated fixes because each is far below the 500-line guideline. Expected size without docs and tests: 150 to 300 lines for the first, about 250 for the second, mostly moved code.

## Rules check

- GENERAL-1: no format enabled, both cycle shapes and version edge cases are handled.
- GENERAL-2: a cycle becomes an error instead of a hang; nothing falls back silently.
- GENERAL-3, RUST-9: the cycle is a typed `Error` variant.
- GENERAL-5, RUST-12: no lock is held across an await; detection has to be free of races.
- GENERAL-11: no dependency is added. `clap` is removed from `examples/http`; approving this plan approves that.
- GENERAL-16: config formats move out of the oversized `source.rs`; `on_demand.rs` (397 lines) must not grow past the limit.
- GENERAL-18: every behaviour change has a test that fails without it.
- GENERAL-20: no contract limit is raised and no retry is added.
- GENERAL-21: the owner decided that the schema owns its version, starting at `1.0.0`.
- RUST-2, RUST-3: new code goes in leaf modules and tests in `tests.rs` files.
- RUST-10: the `expect` in `from_str` becomes an error.
- RUST-11: the version test that uses `catch_unwind` goes away together with the parser it tests.

## Stacks

- **Dependency injection**: base `release/1.0.0`
  1. `fix/di/502/deferred-cycles`: T1, T2
- **Builds and features**: base `release/1.0.0`
  1. `fix/workspace/335/prerelease-and-features`: T3, T4, T5

## Files to touch

- `crates/di/src/container/on_demand.rs`, `crates/di/src/container/resolve.rs`
- `crates/di/src/descriptors/component/store/slots.rs`
- `crates/di/src/primitives/lazy.rs`
- `crates/di/src/error/mod.rs`
- `crates/di/src/container/tests/on_demand/`
- `crates/di/src/transition/node.rs`, `crates/di/src/transition/plan/mod.rs`, `crates/di/src/transition/tests/`
- `crates/tooling-schema/src/lib.rs`, `crates/tooling-schema/src/version.rs` (new), `crates/tooling-schema/src/tests/`
- `crates/cargo-upwell/catalog.example.toml`, `crates/cargo-upwell/src/init/tests.rs`, `crates/cargo-upwell/src/renderer/tests.rs`
- `crates/macros-core/src/app/cli.rs`, `crates/macros-core/src/app/command.rs`, `crates/macros-core/src/app/policy/expand.rs`, `crates/macros-core/src/app/tests/`
- `crates/macros/src/lib.rs`, `docs/named-application-migration.md`
- `examples/http/Cargo.toml`, `Cargo.lock`
- `crates/config/src/managed/mod.rs`, `crates/config/src/managed/source.rs`, `crates/config/src/managed/formats.rs` (new), and the config tests that name TOML
- `.github/workflows/ci.yaml`

## Open questions

- **Should the tooling schema get its own version, starting at 1.0.0?** (owner) Answered: own version, starting at 1.0.0. Until now it equals the package version, which blocks every pre-release.

## Tasks

- [x] **T1 — Cycles through `Lazy` fail instead of hanging (#526)** (GENERAL-1, GENERAL-5, GENERAL-18, GENERAL-20, RUST-9, RUST-12) — tier: senior; depends on: nothing;
  files: `crates/di/src/container/on_demand.rs`, `crates/di/src/container/resolve.rs`, `crates/di/src/descriptors/component/store/slots.rs`, `crates/di/src/primitives/lazy.rs`, `crates/di/src/error/mod.rs`, `crates/di/src/container/tests/on_demand/`, and a new leaf module under `crates/di/src/container/` if the detection needs one;
  senior because this is concurrency and the design is open within the limits in Approach;
  start with the failing tests, each under a `tokio::time::timeout`: a factory awaiting `Lazy::get_or_create` of a component that needs it; the mirror case with the partner built first; two tasks each building one half; plus a test that ordinary concurrent resolution still shares one build, and one for `ScopeContainer::get` during construction;
  if covering two tasks needs a change to how all slots are built, stop and report back instead of widening the change;
  done when: the new tests fail on the base and pass here, and `cargo nextest run -p upwell-di --all-features` and `cargo nextest run -p upwell --test allocation_contracts --all-features` pass
- [x] **T2 — Optional live dependencies in the transition planner (#527)** (GENERAL-18, GENERAL-19) — tier: standard; depends on: nothing;
  files: `crates/di/src/transition/node.rs`, `crates/di/src/transition/plan/mod.rs`, `crates/di/src/transition/tests/mod.rs`, `crates/di/src/transition/tests/rebinding.rs`;
  docs only outside the tests: say on `is_live`, `rebindable` and `live_compatible_with` that an optional dependency is excluded and why;
  tests: a consumer with an optional `Live` dependency whose target changes, and one whose target goes from absent to present, both plan `NodeAction::Replace`; use a registry of their own so the shared fixture keeps its counts;
  done when: `cargo nextest run -p upwell-di --all-features transition` passes
- [x] **T3 — The tooling schema owns its version (#335)** (GENERAL-18, GENERAL-21, RUST-2, RUST-11) — tier: standard; depends on: nothing;
  files: `crates/tooling-schema/src/lib.rs`, `crates/tooling-schema/src/version.rs`, `crates/tooling-schema/src/tests/`, `crates/cargo-upwell/catalog.example.toml`, `crates/cargo-upwell/src/init/tests.rs`, `crates/cargo-upwell/src/renderer/tests.rs`;
  adds: `pub const TOOLING_SCHEMA_VERSION: Version = Version::new(1, 0, 0)`, `const OLDEST_READABLE_SCHEMA: Version = Version::new(1, 0, 0)` and `pub(crate) fn schema_requirement() -> VersionReq` in `version.rs`, with the policy in its module doc; `lib.rs` re-exports the first at its current path;
  tests: `1.0.0`, `1.0.0+build.1` and `1.1.0` are accepted; `0.20.0`, `1.0.0-rc.1`, `1.1.0-rc.1` and `2.0.0` are rejected, for both documents and probe envelopes; a document whose `framework_version` is `1.0.0-rc.1` round-trips;
  done when: `cargo nextest run -p upwell-tooling-schema -p cargo-upwell --all-features` passes, and the `upwell-tooling-schema` tests also pass with its version temporarily set to `1.0.0-rc.1` in a throwaway copy of the worktree, with the output in the report
- [x] **T4 — `app!` needs no direct `clap` (#352)** (GENERAL-18) — tier: standard; depends on: nothing;
  files: `crates/macros-core/src/app/cli.rs`, `crates/macros-core/src/app/command.rs`, `crates/macros-core/src/app/policy/expand.rs`, `crates/macros-core/src/app/tests/`, `crates/macros/src/lib.rs`, `docs/named-application-migration.md`, `examples/http/Cargo.toml`, `Cargo.lock`;
  replace every `::clap` path with `paths.core("clap")` and emit the hidden module and glob import from Approach once per app, with the module name derived from the host's identifier, only when a CLI is generated; change the docs to say that a direct `clap` is needed only to name clap yourself, or use `upwell::clap`;
  tests: the expansion contains no `::clap` root path; two apps in one module compile; an app beside `use upwell::clap;` compiles;
  done when: `cargo nextest run -p upwell-macros-core --all-features` and `cargo check -p upwell-example-http --all-targets` pass with `clap` gone from its manifest, and the other examples still compile
- [x] **T5 — `upwell-config` builds without `toml` (#402)** (GENERAL-1, GENERAL-16, RUST-2, RUST-10) — tier: standard; depends on: nothing;
  files: `crates/config/src/managed/mod.rs`, `crates/config/src/managed/source.rs`, `crates/config/src/managed/formats.rs`, `crates/config/src/managed/source/tests.rs`, `crates/config/src/managed/reload/tests.rs`, `crates/config/src/condition/tests.rs`, `crates/config/src/lib.rs`, `.github/workflows/ci.yaml`;
  move `Parser`, `FormatId`, `Format`, `Toml`, `Yaml` and `Dynamic` to `formats.rs`, keep their public paths, then gate the TOML parts; gate tests that need TOML; add a CI step that runs the four commands below;
  tests: with no format enabled, `ConfigManager::<Dynamic>::from_str("")` returns `ConfigError::UnsupportedFormat`;
  done when: `cargo clippy -p upwell-config --all-targets --no-default-features -- -D warnings` passes alone and with `--features yaml`, `--features di-check` and `--features watch`, the new test passes with `--no-default-features`, and `cargo nextest run -p upwell-config --all-features` passes
- [ ] **Review** — `workflow:review` passes on the whole change

## Deviations

- **T3:** `crates/cargo-upwell/src/command/tests.rs` and `crates/cargo-upwell/tests/command.rs` also changed. They compared the schema with the package version, and one assertion pinned the package version to `0.20.0`, which would fail at every version bump.
- **T4:** the hidden module is not generated per app. It is `upwell::__private::clap_scope` in `src/lib.rs`, and `app!` only emits a glob import of it. A module generated beside the app broke `app!` in function bodies and with some `upwell:` paths. A custom `upwell:` path must therefore re-export all of `upwell`. The compile tests, also for two apps in one module and for an app beside `use upwell::clap;`, are in a new file, `tests/app_clap_scope.rs`.
- **T5:** `crates/config/src/managed/reload/mod.rs`, `crates/config/src/managed/reload/staged.rs` and `crates/config/src/condition.rs` also changed, because their tests need TOML. The CI check is its own job, `config-features`. It also lints with `toml` alone and runs the tests with no features, which `--all-features` never covers.
- **T5:** `FormatId::Toml` stays available without the `toml` feature, as before, so the public enum is the same in every feature set.
- **T1:** the detection is in a new module, `crates/di/src/container/waits.rs`, with one record of waits per process, because a chain of waits can cross scopes. `Hydration` moved out of `on_demand.rs` into `container/hydration.rs` to keep that file small.
- **T1:** a declared `Lazy` or `Deferred` target is built in the same group as its consumer. A factory that awaits `Lazy<B>` while B only defers back to it therefore gets the cycle error. That case hung before.
- **T1:** transient components and `Fresh` rebuilds are built anew for every request, so the record of waits never saw a factory that asks for its own component, and it overflowed the stack. `crates/di/src/container/nesting.rs` now bounds such nested builds: after 8 repeats inside one chain the request fails with the cycle error. The first repeat is not refused, because a factory that stops asking for itself works today. The future that builds missing slots on demand is boxed, so the limit is reached within a 2 MiB stack in a debug build for cycles of up to about 25 components.
- **T1:** `Error` is `#[non_exhaustive]` and `#[must_use]`, and `Error::ConstructionCycle` holds a boxed `ConstructionCycle` struct. The tooling failure report has its own code for it, `upwell/tooling-construction-cycle`.
