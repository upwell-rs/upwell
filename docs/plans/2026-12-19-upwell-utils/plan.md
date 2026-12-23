# upwell-utils: shared secret, live-cell and format crates (#523)

**Branch:** feat/di/523/upwell-live
**Issue:** #523

## Goal

Step 2 of epic #515's order of work. A new repository, `upwell-rs/upwell-utils`, holds three small
crates that several projects need without pulling in a framework:

- `upwell-secret`: aquifer's `Secret<T>`, moved.
- `upwell-live`: one hot-reload cell, `Live<T: ?Sized, M = ()>`, replacing aquifer's `Live<T>` and
  the swappable cell inside upwell-di's `Live<T>`.
- `upwell-format`: the shared format core that aquifer and fast-http each built on their own.
  The spec core (#218, #230) is built on it.

aquifer and upwell switch to them in the same plan. upwell-di adopts `upwell-live` before 1.0
(Q24), so `upwell-live` reaches its own 1.0 first. Design: the upwell-utils design doc
(https://claude.ai/artifact/KTwtFQC8iqbvZqFbu57ZSR), sections "Shared live-reload core" and
"Shared format core".

## Acceptance criteria

- `upwell-rs/upwell-utils` exists as one Cargo workspace with crates under `crates/`. It has:
  - edition 2024, licence `MIT OR Apache-2.0`;
  - `unsafe_code = "forbid"` and `missing_docs = "warn"`;
  - a `rust-version` per crate, checked in CI;
  - CI for fmt, `cargo lint` (`-D warnings`), docs (`-D warnings`), cargo-deny, a build of each
    crate with `--all-features` and with `--no-default-features`, and nextest on Linux, macOS
    and Windows;
  - release-plz releasing each crate independently through `retrokiller543/release-flow`;
  - the worktree setup that upwell has (#536).
- **upwell-secret** behaves exactly like aquifer's `Secret<T>`:
  - its `Debug` prints `Secret(..)`;
  - it has no `Display`, `Serialize`, `PartialEq` or `Hash`;
  - the `serde` feature deserializes it exactly as `T`;
  - the `zeroize` feature forwards `Zeroize` and `ZeroizeOnDrop`.
- **upwell-live:**
  - `Live<T: ?Sized, M = ()>` is a read handle; a separate `Publisher<T, M>` writes to it.
  - A publish never moves the generation backwards, even under concurrent publishers (tested).
  - `Live<dyn Trait>` works.
  - Value and metadata are published in one step.
- **upwell-format** provides:
  - stateless `Format` unit types with an id, file extensions and media types;
  - separate `Encode<T>` and `Decode<T>` traits;
  - a type-level `FormatSet` (`Nil`, `Cons`, tuples, any single format) looked up by id,
    extension or media type;
  - a `FormatError` whose `Display` never contains the payload;
  - `Json`, `Toml`, `Yaml` and `Postcard`, each behind a feature.
- Version `0.1.0` of all three crates is on crates.io.
- aquifer (`release/stable-api`) depends on `upwell-secret` and `upwell-live`:
  - `aquifer::Secret` and `aquifer::Live` are re-exports, so no copy of either type remains in
    aquifer;
  - every aquifer test passes unchanged, apart from imports.
- upwell-di's `Live<T>` stores its swappable and rooted cells in `upwell-live`:
  - every public path and method (`Live`, `Dep`, `LiveRef`, `LiveCell`, `LiveRebind`, `new`,
    `replace`, `snapshot`, `get`) is unchanged;
  - `Live<dyn Trait>` still fits `StoredValue`;
  - fixed handles stay a bare `Arc<T>`;
  - `just test` passes.
- upwell-client keeps `Encodes<T>` / `Decodes<T>` as the transport seam, and gains a bridge from a
  transport's `upwell_format` format to them:
  - `StreamEncode` / `StreamDecode` encode through `upwell_format::Postcard`;
  - `upwell-client` no longer depends on `postcard` directly;
  - nothing public is removed.
- `upwell-live` `1.0.0` is released once aquifer and upwell-di both use it.

## Approach

**Order.** The crates are built and released first, so aquifer and upwell depend on published
versions and never on git dependencies.

```text
 upwell-utils (new repo)               aquifer              upwell (base release/1.0.0)
 T1 scaffold + secret  → master
 T2 live    ─┐ stack                   T5 adopt secret,     1 T6 di adopts live
 T3 format  ─┘                            live              2 T7 client adopts format
 T4 release 0.1.0 ──────────────────► T5, T6, T7 ──────────► T8 upwell-live 1.0.0
```

**upwell-utils repository.** It copies upwell-security's workspace conventions: `.cargo/config.toml`
alias `lint`, `.config/nextest.toml` with a `ci` profile, the justfile recipes, `ci.yml`,
`release.yml`, `dependabot.yml` and `deny.toml`. It differs in these ways:
- The root `Cargo.toml` is a virtual workspace (no root package).
- The licence is `MIT OR Apache-2.0`, as aquifer's is, with `LICENSE-MIT` and `LICENSE-APACHE`.
- Each crate has its own version and tag (`<crate>-v{{version}}`) and its own hand-written
  `CHANGELOG.md` in Keep a Changelog form, starting at `## [Unreleased]`. There is no
  `version_group`.
- `rust-version = "1.85"`, the floor for edition 2024, is set per crate and checked by a `msrv` CI
  job.
- `deny.toml` allows `Apache-2.0`, `MIT` and `Unicode-3.0`, and bans `openssl` / `openssl-sys`.
- `mise.toml`, `scripts/install-hook.sh`, `scripts/worktree-setup.sh` and the `just setup` recipe
  are copied from upwell (#536), with codegraph pinned.
- Test modules live in sibling `tests.rs` files, as in upwell.

The repository is created empty under `upwell-rs`. T1 is its first commit on `master`. T2 and T3
are a GitHub stack of two pull requests on `master`.

**upwell-secret** (`crates/secret`) is aquifer's `src/secret.rs` and `src/secret/zeroize.rs`
without the `DescribedValue` impl, which stays in aquifer. Features: `serde` (transparent
`Deserialize`) and `zeroize` (with `zeroize/serde`). Default features: none. The generic tests
move with it: Debug redaction, `into_exposed` / clone, zeroize in place, and `ZeroizeOnDrop`. A new
test checks that `serde` deserializes exactly as `T`. The decode tests stay in aquifer.

**upwell-live** (`crates/live`, depends on `arc-swap` 1.9) generalizes aquifer's
`src/reload/live.rs`:

```rust
pub struct Published<T: ?Sized, M = ()> { /* generation: u64, value: Arc<T>, meta: M */ }
impl<T: ?Sized, M> Published<T, M> {
    pub fn new(generation: u64, value: Arc<T>, meta: M) -> Self;
    pub fn generation(&self) -> u64;
    pub fn value(&self) -> &Arc<T>;
    pub fn meta(&self) -> &M;
}
pub struct Live<T: ?Sized, M = ()>;        // read handle, Clone; one Arc<ArcSwap<Published<T, M>>>
impl<T: ?Sized, M> Live<T, M> {
    pub fn get(&self) -> LiveGuard<T, M>;   // lock-free guard, Deref<Target = T>
    pub fn snapshot(&self) -> Arc<T>;       // owned value (aquifer's `get` today)
    pub fn generation(&self) -> u64;
    pub fn current(&self) -> Arc<Published<T, M>>;
    pub fn ptr_eq(&self, other: &Self) -> bool;
}
pub struct Publisher<T: ?Sized, M = ()>;   // write half, Clone
impl<T: ?Sized, M> Publisher<T, M> {
    pub fn new(value: Arc<T>, meta: M) -> Self;           // generation 0
    pub fn from_published(record: Published<T, M>) -> Self;
    pub fn reader(&self) -> Live<T, M>;
    pub fn replace(&self, value: Arc<T>, meta: M) -> u64; // stores at generation + 1, returns it
    pub fn publish(&self, next: Arc<Published<T, M>>) -> bool; // stored only if newer
    pub fn downgrade(&self) -> WeakPublisher<T, M>;
    pub fn ptr_eq(&self, other: &Self) -> bool;
}
pub struct WeakPublisher<T: ?Sized, M = ()>;
impl<T: ?Sized, M> WeakPublisher<T, M> {
    pub fn upgrade(&self) -> Option<Publisher<T, M>>;
    pub fn is_alive(&self) -> bool;  // a Live or Publisher still holds the cell
}
```

- `publish` keeps aquifer's rule: a fast-path generation check, then `rcu`, and it stores only when
  `current.generation < next.generation`.
- `replace` is an `rcu` that takes the current generation plus one.
- `Debug` prints the generation and the value.
- `Published` is `Sized`, because it holds `Arc<T>`, so `Arc<ArcSwap<Published<dyn Trait>>>` is
  a thin pointer.

Two parts of the design doc's shared core are left out, because neither has a second user: the
type-erased cell handle and the prepared swap. They stay in upwell-di as `LiveCell` and
`LiveRebind`.

**upwell-format** (`crates/format`, std only by default):

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FormatId(&'static str);          // const fn new, as_str, Display
pub trait Format: 'static {
    const ID: FormatId;
    const EXTENSIONS: &'static [&'static str] = &[];
    const MEDIA_TYPES: &'static [&'static str] = &[];
}
pub trait Encode<T: ?Sized>: Format { fn encode(value: &T) -> Result<Vec<u8>, FormatError>; }
pub trait Decode<T>: Format { fn decode(bytes: &[u8]) -> Result<T, FormatError>; }

#[non_exhaustive] pub enum Key<'a> { Id(&'a str), Extension(&'a str), MediaType(&'a str) }
pub trait FormatSet: 'static {
    const LEN: usize;
    fn id(index: usize) -> Option<FormatId>;
    fn find(key: Key<'_>) -> Option<usize>;   // first member that claims the key
}
pub trait EncodeSet<T: ?Sized>: FormatSet {
    fn encode(index: usize, value: &T) -> Result<Vec<u8>, FormatError>;
}
pub trait DecodeSet<T>: FormatSet { fn decode(index: usize, bytes: &[u8]) -> Result<T, FormatError>; }
pub struct Nil;  pub struct Cons<H, Tl>(PhantomData<fn() -> (H, Tl)>);
// impl FormatSet for every F: Format (a set of one), for Nil, for Cons, and for tuples of 1 to 6.

pub struct FormatError { /* format: FormatId, kind: FormatErrorKind,
                            location: Option<Location>, source: Option<Box<dyn Error + Send + Sync>> */ }
#[non_exhaustive] pub enum FormatErrorKind { Syntax, Data, Unsupported, Other }
pub struct Location { pub line: usize, pub column: usize }
```

- **Key matching:**
  - an extension matches exactly, as in aquifer;
  - a media type matches on its essence, case-insensitively and ignoring parameters, as
    fast-http's `match_content_type` does;
  - an id matches exactly.
  - Out of range or no match gives `None` from `find`, and `Unsupported` from `encode` /
    `decode`.
- **`FormatError`:**
  - its `Display` prints the format, the kind and the location, never the payload;
  - `source()` gives the parser's error, documented as possibly quoting input;
  - constructors are `FormatError::syntax`, `::data`, `::unsupported` and `::other`, each taking
    the `FormatId`;
  - a protocol maps it to its own status code. The core has no status code.
- **Per-call context** (fast-http's `&Parts`) stays out of the core. fast-http adds its own
  `EncodeWith<T, Cx>`, which any `Encode<T>` satisfies, in its own repository.
- **Formats:**
  - `Json` (`serde_json`, `.json`, `application/json`);
  - `Toml` (`toml`, `.toml`, `application/toml`);
  - `Yaml` (`serde_yaml_ng`, as in aquifer; `.yaml`, `.yml`, `application/yaml`);
  - `Postcard` (`postcard` with `alloc`, no extension, `application/x-postcard`).
  - Each is a unit struct behind a feature of the same name, with `Encode<T: Serialize>` and
    `Decode<T: DeserializeOwned>` blanket impls.
  - `Enabled` is the chain of the enabled formats in that order, ending in `Nil`.
- **Out of scope:** aquifer's `ConfigValue` formats and fast-http's media-negotiated bodies move
  onto `upwell-format` in follow-up plans in those repositories.

**Releases (T4, T8).** Publishing needs the `CARGO_REGISTRY_TOKEN` and `RELEASE_PLZ_TOKEN` secrets
on the new repository. The owner sets them and merges each release pull request, so T4 and T8 are
the owner's steps that the plan waits on.
- `upwell-secret` stays `0.x` until a second project uses it in a release (aquifer plus
  upwell-security or the session crate, a follow-up).
- `upwell-format` stays `0.x` until aquifer or fast-http adopts it. That has to happen before
  upwell 1.0, because #230's spec bounds name its traits; it is recorded as a follow-up.

**aquifer (T5).**
- Branch `feat/reload/523/upwell-utils` on `release/stable-api`.
- Depend on `upwell-secret = "=0.1.0"` and `upwell-live = "=0.1.0"`, pinned exactly as aquifer
  pins its own crates.
- `aquifer::Secret` becomes `pub use upwell_secret::Secret`. aquifer keeps its `Codec` and
  `DescribedValue` impls for it; the orphan rule allows them because the traits are aquifer's.
- aquifer's `serde` and `zeroize` features turn on the matching features of `upwell-secret`.
- `aquifer::Live<T>` becomes `pub type Live<T> = upwell_live::Live<T, ConfigSnapshot>` with
  `ConfigSnapshot` still `pub(crate)`. Two methods are renamed:

  | Today | After the switch |
  |---|---|
  | `Live::get() -> Arc<T>` | `Live::snapshot()` |
  | guard read | `Live::get()` |

  This is breaking. aquifer is still a pre-release, and its changelog says so.
- `Reloader::bind` holds a `Publisher`. `TypedBinding` holds a `WeakPublisher`, and liveness is
  checked through `is_alive`.
- The deferred commit calls `Publisher::publish`.
- `src/reload/live.rs` and `src/secret.rs` keep only re-exports and aquifer's own impls.
- aquifer's changelog is hand-written: add the entries under `## [Unreleased]`.

**upwell-di (T6).**
- `SwapCell.current: ArcSwap<Arc<T>>` becomes an `upwell_live::Publisher<T>`.
- `Live::replace`, `snapshot`, `get`, `rebind`, `stored_instance` and the cell pointer identity go
  through it. `LiveRef` stays upwell-di's own type and wraps `LiveGuard`.
- `Slot`, `RootSlot`, `Fixed`, `LiveCell`, `LiveRebind`, `with_value` and the `Injectable` impls
  are unchanged.
- A test asserts `size_of::<Live<dyn Trait>>() <= size_of::<[usize; 3]>()`.
- upwell-config's `Cfg<T>` is not touched. Its value and snapshot become atomic when config moves
  onto aquifer (#518, option B).
- No public API changes, so upwell's generated CHANGELOG needs nothing. The PR body says so.

**upwell-client (T7).**
- Add `pub trait FormatTransport { type Format: Format; }` and these blanket bridges in
  `codec.rs`:

  ```rust
  impl<P: FormatTransport + Send + Sync, T> Encodes<T> for P where P::Format: Encode<T>
  impl<P: FormatTransport + Send + Sync, T> Decodes<T> for P where P::Format: Decode<T>
  ```

  A transport that implements `Encodes` itself keeps working. Coherence allows both, because a
  downstream type that does not implement `FormatTransport` does not overlap the blanket.
- `From<FormatError> for CodecError` maps `Syntax`, `Data` and `Unsupported` to `bad_input` and
  everything else to `internal`, and the message is the error's `Display`.
- The postcard blankets in `stream_codec.rs` call `upwell_format::Postcard`.
- `upwell-client` depends on `upwell-format` with `postcard`, and drops its direct `postcard`
  dependency.
- The facade re-exports `FormatTransport` beside `Encodes` / `Decodes`.

## Rules check

- GENERAL dependency rules:
  - The new dependencies are `arc-swap` (upwell-live), and `serde`, `serde_json`, `toml`,
    `serde_yaml_ng`, `postcard` and `zeroize`, all optional features.
  - All are already in aquifer's or upwell's tree.
  - upwell gains `upwell-live` and `upwell-format`, both first-party. This plan's approval is the
    dependency approval.
- GENERAL typed errors: `FormatError` with `FormatErrorKind`. There are no `String` errors in the
  new crates, and `CodecError` converts from `FormatError`.
- GENERAL tests:
  - Each behaviour ships with a test: generation never backwards under concurrency, `dyn Trait`
    cells, payload-free error `Display`, key lookup per kind, and the client bridge.
  - Tests live in sibling `tests.rs` files.
- GENERAL compatibility:
  - upwell's public API is unchanged in T6 and T7; T7 only adds.
  - aquifer's `Live::get` rename is a documented pre-release break.
- RUST public API:
  - `#[non_exhaustive]` on `Key` and `FormatErrorKind`.
  - `Live`, `Publisher`, `WeakPublisher` and `LiveGuard` are `Send` / `Sync` when `T` and `M` are.
- RUST unsafe: `unsafe_code = "forbid"` in every upwell-utils crate.
- RUST docs: `missing_docs = "warn"`; each crate has a README and crate docs with an example.
- CLAUDE.md, CHANGELOG: upwell's is generated and never hand-edited. upwell-utils and aquifer
  changelogs are hand-written, as those repositories do.
- PR size: each pull request stays under about 1,000 code lines. T3 is the largest, at about
  700–900.
- GitHub stacks:
  - T2 and T3 are one stack in upwell-utils.
  - T6 and T7 are one stack in upwell.
  - T5 stands alone in aquifer, because a stack can't span repositories.

## Stacks

- **upwell**: base `release/1.0.0`
  1. `feat/di/523/upwell-live`: T6
  2. `feat/client/515/upwell-format`: T7
- **No branch**: T1, T2, T3, T4, T5, T8

## Files to touch

upwell-utils (new, `/home/tosic-killer/dev/upwell-rs/upwell-utils`):
- `Cargo.toml`, `.cargo/config.toml`, `.config/nextest.toml`, `justfile`, `deny.toml`,
  `release-plz.toml`, `mise.toml`, `.gitignore`
- `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `.github/dependabot.yml`
- `scripts/install-hook.sh`, `scripts/worktree-setup.sh`
- `README.md`, `CONTRIBUTING.md`, `LICENSE-MIT`, `LICENSE-APACHE`
- `crates/secret/{Cargo.toml, README.md, CHANGELOG.md, src/lib.rs, src/zeroize.rs, src/tests.rs}`
- `crates/live/{Cargo.toml, README.md, CHANGELOG.md, src/lib.rs, src/published.rs, src/live.rs, src/publisher.rs, src/tests.rs}`
- `crates/format/{Cargo.toml, README.md, CHANGELOG.md, src/lib.rs, src/id.rs, src/format.rs, src/error.rs, src/key.rs, src/set.rs, src/set/tests.rs, src/formats/{mod.rs, json.rs, toml.rs, yaml.rs, postcard.rs, tests.rs}, src/enabled.rs}`

aquifer (`/home/tosic-killer/dev/upwell-rs/aquifer`, `release/stable-api`):
- `Cargo.toml`
- `src/secret.rs`, `src/secret/zeroize.rs`, `src/secret/tests.rs`
- `src/reload/live.rs`, `src/reload/binding.rs`, `src/reload/reloader.rs`, `src/reload/tests.rs`
- `src/lib.rs`, `CHANGELOG.md`

upwell:
- `Cargo.toml`, `crates/di/Cargo.toml`
- `crates/di/src/descriptors/component/live.rs`, `crates/di/src/descriptors/component/live/tests.rs`
- `crates/client/Cargo.toml`, `crates/client/src/codec.rs`, `crates/client/src/codec/tests.rs`
- `crates/client/src/stream_codec.rs`, `crates/client/src/lib.rs`, `crates/client/README.md`
- `src/lib.rs`

## Open questions

- **Which crates go in the first cut?** (owner) Answered: all three: secret, live and format (Q22).
- **Does the cell publish a value and its metadata together?** (owner) Answered: yes, `Live<T, M = ()>` (Q23).
- **Does upwell-di adopt upwell-live before 1.0?** (owner) Answered: yes, with `upwell-live` stabilised first (Q24).
- **Crate names?** (owner) Answered: `upwell-secret`, `upwell-live`, `upwell-format` (Q25).

The names are free on crates.io (checked 2026-12-19). Creating the repository and the first push to
its `master` are asked for when T1 is done.

## Tasks

- [x] **T1 — upwell-utils workspace and upwell-secret, the first commit on master**
  (GENERAL deps, RUST unsafe, RUST docs) — done when: `just check` and `just test` pass in
  `/home/tosic-killer/dev/upwell-rs/upwell-utils`, and the owner approved creating the repository
  and pushing `master`
  - [ ] **T1.1 — workspace scaffold** — tier: standard; files: everything under "upwell-utils"
    above except `crates/`; copy: upwell-security's `.cargo/config.toml`,
    `.config/nextest.toml`, `justfile`, `.github/*`, `deny.toml`, `release-plz.toml`, and
    upwell's `mise.toml`, `scripts/install-hook.sh`, `scripts/worktree-setup.sh` and `setup`
    recipe; changes: those listed under Approach "upwell-utils repository"; done when:
    `cargo metadata --format-version 1 >/dev/null` succeeds with `members = ["crates/*"]`
  - [ ] **T1.2 — upwell-secret** — tier: junior; depends on: T1.1; files: `crates/secret/**`;
    copy: aquifer `src/secret.rs` `Secret` and `src/secret/zeroize.rs`, without the
    `DescribedValue` impl (aquifer `src/secret.rs:102-106`);
    adds: features `serde = ["dep:serde"]`, `zeroize = ["dep:zeroize", "zeroize/serde"]`,
    no default features, `rust-version = "1.85"`;
    tests in `src/tests.rs`: `debug_prints_redacted` (`format!("{:?}", Secret::new("pw"))` →
    `"Secret(..)"`), `into_exposed_returns_value`, `clone_keeps_value`,
    `deserializes_like_inner` (`serde_json::from_str::<Secret<String>>("\"pw\"")` → exposes
    `"pw"`), `zeroize_wipes_in_place`, `zeroizing_inner_is_zeroize_on_drop` (a static assertion
    that `Secret<Zeroizing<String>>: ZeroizeOnDrop`);
    done when: `cargo nextest run -p upwell-secret --all-features` and
    `cargo check -p upwell-secret --no-default-features` pass
- [x] **T2 — upwell-live** — tier: senior (concurrent publish, and a public API that freezes at
  1.0); depends on: T1; files: `crates/live/**`; approach: Approach "upwell-live";
  tests: concurrent publishers (8 threads, interleaved `publish` of generations 1..=1000)
  end on 1000 and never let a reader see a lower generation than one it saw earlier;
  `publish` of an older generation returns `false` and leaves the cell; `replace` returns
  generation + 1; `Live<dyn Display>` reads through `get` and `snapshot`;
  `WeakPublisher::is_alive` is false once every `Live` and `Publisher` is dropped;
  `size_of::<Live<dyn Display>>() == size_of::<usize>()`; branch `feat/live/523/live-cell` in
  upwell-utils; done when: `just check` and `just test` pass
- [x] **T3 — upwell-format** — depends on: T1 (branch `feat/format/515/format-core`, stacked on
  T2's) — done when: `just check` and `just test` pass, and
  `cargo hack check -p upwell-format --each-feature` passes
  - [ ] **T3.1 — contract: id, format traits, key and error** — tier: standard;
    files: `crates/format/{Cargo.toml, src/lib.rs, src/id.rs, src/format.rs, src/key.rs, src/error.rs}`;
    adds: the signatures under Approach "upwell-format" except sets and formats; tests in
    `src/error/tests.rs`: `display_never_contains_payload` (a `serde_json` error from
    `{"pw": "hunter2"` decoded → `Display` has no `hunter2`), and media-type essence matching
    (`"Application/JSON; charset=utf-8"` matches `application/json`);
    done when: `cargo nextest run -p upwell-format` passes
  - [ ] **T3.2 — sets** — tier: standard; depends on: T3.1; files: `src/set.rs`,
    `src/set/tests.rs`; copy: aquifer-value `src/format/set.rs` (`Nil`, `Cons`, the blanket
    impl, the tuple macro) and fast-http `crates/format/src/set.rs` (`EncodeSet` /
    `DecodeSet` by index); tests: `find` per key kind and first-claimant order, a miss →
    `None`, out-of-range `encode` → `FormatErrorKind::Unsupported`; done when:
    `cargo nextest run -p upwell-format` passes
  - [ ] **T3.3 — serde formats** — tier: junior; depends on: T3.1; files: `src/formats/**`;
    adds: `Json`, `Toml`, `Yaml`, `Postcard` unit structs, ids `json`, `toml`, `yaml`,
    `postcard`, the extensions and media types under Approach, `Encode<T: Serialize>` /
    `Decode<T: DeserializeOwned>` blanket impls mapping parser errors to `FormatError::syntax`
    with the location where the parser gives one, else `::data`; features `json`, `toml`,
    `yaml`, `postcard`, `serde` (implied by each); tests in `src/formats/tests.rs`: a
    round-trip of `struct Point { x: i32, y: i32 }` per format, and a syntax error per text
    format with a location; done when: `cargo nextest run -p upwell-format --all-features`
    passes
  - [ ] **T3.4 — Enabled, re-exports and docs** — tier: junior; depends on: T3.2, T3.3;
    files: `src/enabled.rs`, `src/lib.rs` re-exports, `README.md`, `CHANGELOG.md`; adds:
    `pub type Enabled` built in the order Json, Toml, Yaml, Postcard, ending in `Nil`, with
    one `cfg` arm per feature combination generated by a macro, as in aquifer-value's
    `enabled_chain!`; done when: `cargo hack check -p upwell-format --each-feature` passes
- [x] **T4 — release 0.1.0 of the three crates** — tier: owner; depends on: T2, T3; the owner
  sets the two release secrets and merges the release pull requests; done when:
  `cargo info upwell-secret@0.1.0`, `upwell-live@0.1.0` and `upwell-format@0.1.0` resolve
- [ ] **T5 — aquifer adopts upwell-secret and upwell-live** — tier: standard; depends on: T4;
  files: the aquifer files above; approach: Approach "aquifer"; branch
  `feat/reload/523/upwell-utils` on `release/stable-api`; done when: aquifer's `just check`
  passes and `rg 'struct (Secret|Live)\b' src` in aquifer finds nothing
- [x] **T6 — upwell-di stores its swappable cells in upwell-live** — tier: senior (cell
  internals, `?Sized` storage and the inline `StoredValue` size); depends on: T4; files: the
  upwell-di files above and `Cargo.toml`; approach: Approach "upwell-di"; done when:
  `just test` and `cargo clippy --workspace --all-targets --all-features` pass, and
  `cargo public-api -p upwell-di` (or a diff of `cargo doc` items) shows no change
- [x] **T7 — upwell-client bridges upwell-format** — tier: standard; depends on: T4, T6;
  files: the upwell-client files above and `src/lib.rs`; approach: Approach "upwell-client";
  tests in `crates/client/src/codec/tests.rs`: a `FormatTransport` with `Format = Json`
  encodes and decodes through `Encodes` / `Decodes`; a hand-written `Encodes` impl on another
  type still compiles; `FormatError` with `Syntax` → `CodecError` with the bad-input status;
  done when: `just test` passes and `cargo tree -p upwell-client -e normal --depth 1` shows
  no `postcard`
- [ ] **T8 — upwell-live 1.0.0** — tier: owner; depends on: T5, T6; once aquifer and upwell-di
  both use it on their integration branches, bump `crates/live` to `1.0.0` in upwell-utils
  (release pull request, merged by the owner) and move aquifer and upwell onto `1.0`; done
  when: `cargo info upwell-live@1.0.0` resolves
- [ ] **Review** — `workflow:review` passes on each branch

## Follow-ups (not in this plan)

- aquifer's formats move onto `upwell-format` (`Decode<ConfigValue>`, with `Render` as
  `Encode`), then `upwell-format` 1.0. That is needed before upwell 1.0, because #230's bounds
  name its traits.
- fast-http moves onto `upwell-format`, adding `EncodeWith<T, Cx>` for `&Parts`.
- upwell-security and the session crate adopt `upwell-secret`, which is its second user, and
  then `upwell-secret` 1.0.
- upwell-rpc and upwell-http implement `FormatTransport` instead of hand-written codecs.
- upwell-config's closed `Format` enum moves onto keyed sets when config becomes a plugin
  (#518).

## Deviations

- **T1, review round 1 (2026-12-19).** upwell-utils is outside the workflow mod, so its gate is kept by hand in `upwell-utils/.tasks/master/review-findings.md`. Fixes that change the plan's details:
  - New crates start at `version = "0.0.0"`, not 0.1.0: release-flow treats 0.0.0 as never released, and T4 releases 0.1.0 through its `version` input.
  - `release.yml` releases one crate per run (`manifest`, `changelog`, `tag-prefix: <crate>-v` per crate), because release-flow handles one crate or a lockstep workspace per run.
  - CI's build matrix lists only the crates that exist; T2 and T3 add `upwell-live` and `upwell-format` with their crates.
  - `[workspace.dependencies]` holds only what a crate uses; T2 adds arc-swap, T3 adds postcard, serde_yaml_ng and toml.
  - upwell-secret features: `serde = ["dep:serde", "zeroize?/serde"]` and `zeroize = ["dep:zeroize"]`, so `zeroize` alone pulls in no serde.
  - The scaffold also has `.env.example`, and `.gitignore` ignores `.codegraph/` and `.DS_Store`.
- **T1, review round 2 (2026-12-19), deferred to T2.** release-plz acts on the whole workspace even when release-flow passes one crate's manifest. Before T2 adds `upwell-live`, give each crate its own release-plz config (`[workspace] release = false` plus a `[[package]]` with `release = true`) passed through release-flow's `config` input in both `release-pr` and `publish`, or mark crates not yet released `publish = false`. Otherwise one crate's publish run could publish a sibling (even at 0.0.0), and a release PR could bump siblings.
- **T2 (2026-12-19), from the implementer.**
  - F19 is fixed in its own commit: each crate has `.github/release-plz/<crate>.toml` (`[workspace] release = false` plus that crate's `[[package]]` with `release = true`), and `release.yml` passes it through release-flow's `config` input. The root `release-plz.toml` is gone, so no run can fall back to a config covering the whole workspace. Verified with release-plz 0.4.3: `update` processes only the configured crate.
  - `WeakPublisher` also implements `Clone`, which T2's API list leaves out. aquifer's `staged()` clones the weak handle into each publish closure. The change is additive.
  - `replace` panics when the generation is `u64::MAX`, and says so in its docs. It doesn't saturate, because saturating would give two values the same generation.
  - For T6: keep a `Live<T>` beside the `Publisher<T>` in `SwapCell`, so reads don't clone an `Arc`.
  - **T4 is blocked on release-flow (Q28).** `release-plz set-version` with a bare version fails in a workspace with several crates and no workspace version; it needs `<package>@<version>`.
- **T3.4:** `Enabled` is built by a macro that chains one cfg'd type alias per format (Json, Toml, Yaml, Postcard, onto `Nil`) instead of writing 16 cfg arms; it resolves to the same 16 types.
- **T3.1/T3.2:** `Key::matches`, `media_type_essence` and `media_type_matches` are public (the replacement for fast-http's content-type matching). A single `F: Format` also encodes and decodes as a set of one.
- **T3.3:** TOML and YAML decode `T` directly; on failure they re-parse the input as `toml::Table` / `serde_yaml_ng::Value`: if that also fails the error is a syntax error, otherwise a data error (successful decodes never go through an intermediate value, which could change tags, `!!binary` or datetimes). A wrong type or missing field is a data error in every format. Columns count characters, from 1, in every format.
- **T3 tidying pass:** each crate's README is its crate documentation (`#![doc = include_str!("../README.md")]`); CI checks that the `[workspace]` tables of `.github/release-plz/*.toml` agree, and runs upwell-format's tests with each feature on its own (`cargo hack test --each-feature`).
- **T3 and after (2026-12-19/20).** The owner decided that every repository's changelogs are generated by release-plz (`changelog_update = true`); the hand-written `CHANGELOG.md` files were removed. CI tests `upwell-format` with `cargo hack test --feature-powerset`.
- **Release setup replaced (2026-12-20).** The owner asked for the same release workflow as rupa, vetter, aquifer and upwell-security, adding only the crate choice. release-flow v1.2.0 (retrokiller543/release-flow #2, #3) added a `package` input, so upwell-utils has one root `release-plz.toml` and `release.yml` passes `package` (`@v1`); the per-crate configs and the CI check comparing them are gone. T4 done: the three crates are at 0.1.0 on crates.io.
- **T5 and T8 leave this plan (2026-12-20).** The owner takes both outside this session. T5's work so far is on the local aquifer branch `feat/reload/523/upwell-utils` (400594d, a55c3b5; `just check` passes; no review gate or PR yet). This plan finishes with T6, T7 and their review gates; T7 depends only on T4 and T6.
- **T6 (2026-12-20), from the implementer.** `SwapCell<T>` is no longer behind its own `Arc`: `Slot::Swappable` holds a `Publisher<T, CellMeta<T>>` and a `Live<T, CellMeta<T>>` over one cell, and the `rebound` flag and the root's `Weak` travel as the published metadata `M` instead of an `AtomicBool` and a field. This keeps the first `Dep` at 2 allocations (test unchanged). `replace` and `rebind` loop over `Publisher::publish` so a racing replace cannot drop the `rebound` flag; `same_cell` compares through `Publisher::ptr_eq`. The cell types moved to `live/cell.rs`. Public API unchanged (`cargo semver-checks`: no update required).
- **T7 (2026-12-20).** The owner approved `upwell-client` depending on `upwell-format` 0.1, noting that `upwell-format` will soon change substantially to better fit what aquifer needs; the bridge (`FormatTransport`, the stream codecs) will follow that change. Review round 1 made encode failures internal errors and kept each `FormatError` as `source()`; `StreamDecodeError` became a struct (`message` plus source).
