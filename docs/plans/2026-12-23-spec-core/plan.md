# Spec core: `#[spec]` traits and `#[handlers] impl Spec for T`

**Branch:** feat/spec/227/contract
**Issue:** #218, #219, #361 (sub-issues #227, #228, #229, #230)

## Goal

Give protocol crates one framework-owned lowering for service specs. A protocol exports its own
`#[spec]` as `SpecArgs<Ext>` over `upwell_macros_core::spec::expand`, the same way `#[handlers]`
is `MethodArgs<Ext>` over `methods::expand`. The framework owns the lowered trait, the public
`ops` markers, the descriptor, the client and the hidden bridge items; the protocol owns method
parsing, dispatch and route tokens. The impl side lets a protocol's `#[handlers]` accept
`impl Spec for T`, with context parameters for route-level DI.

This is step 3 of epic #515. The seam freezes at 1.0, so the plan keeps it small and proves it in
this repository with a test protocol; RPC and HTTP implement their side later.

It also builds the descriptor catalog of #361, because #219 registers each spec implementation
through it: every descriptor names the type it describes, so tooling can list all descriptors of a
type without knowing their kinds.

## Acceptance criteria

From #227:

- Common `#[spec]` arguments (`id`, `version`, `name`, `ops`, `default_codec`, `extends`,
  `upwell`, `crate`) parse; any other key goes to the extension, and an unknown key gives the
  existing "unknown argument" diagnostic.
- The extension hook runs once per trait method; a method it does not claim is left unchanged.
- `Operation` exposes name, shape, input, output and error with no serde bounds.
- `upwell-spec` builds for `wasm32-unknown-unknown`; the protocol's call context, registration
  type and op trait come from `SpecContext`, never from a path written in the framework.
- UI tests lock the diagnostics for malformed common arguments and unsupported parameter patterns.

From #228:

- A claimed `async fn` lowers to `fn … -> impl Future<Output = …> + Send`; the trait gains
  `Sized + Send + Sync + 'static`; unclaimed methods keep their form.
- Provided operations keep their default bodies; required and provided operations both get a
  bridge.
- The hidden descriptor, registration and per-operation call bridges have default bodies and are
  reachable through an imported, renamed or re-exported trait path.
- A compile-fail case puts a non-`Send` implementation error at the implementer's method.

From #229:

- Each claimed operation gets a public marker with the right `Operation` types, name and `Shape`.
- `SPEC` records id, version, name, operations, protocol name, spec crate name and version, and
  the specs it extends.
- `#[spec(ops = …)]` renames the ops module; the default name is the trait name in snake case.

From #230:

- Client methods come from the existing `ClientMethod` assembly, not a second implementation.
- Each marker implements `CallableWith<C>`, bounded only on a capability plus `Encodes` and
  `Decodes`.
- Server items sit under `#[cfg(feature = "server")]`, client items under
  `#[cfg(feature = "client")]`, evaluated in the spec crate; a spec crate that declares neither
  feature gets an error that names the `[features]` entries to add.
- Rust docs reach the client; a client-only build and a server-only build both compile.

From #219:

- `#[handlers] impl Spec for T` is an ordinary trait impl: a missing or mistyped method is rustc's
  own error.
- Parameter classification belongs to the protocol extension; a context parameter before a spec
  parameter is a spanned error.
- A method with context parameters is split in three: the trait method with the spec signature,
  the override of its `__upwell_call_<op>` bridge, and a hidden inherent fn with the user's body.
- Each context parameter emits the same `di-check` assertion as a handler parameter today.
- Registration uses only `<T as Spec>::__UPWELL_*`; provided operations are registered although
  they are not in the impl block.
- Spec impls coexist with inherent `#[handlers]` blocks, `#[methods]`, `#[hook]` and other spec
  impls on the same type.
- A direct call of a method with context parameters outside an invocation panics, naming the
  method and its context parameters.

From #361:

- One type with a component descriptor and two independently registered descriptors of other
  kinds is found by erased enumeration and by typed lookup.
- A fixture crate outside the framework defines a new descriptor kind with public API only, and
  changes neither the framework nor an aggregate impl on the subject type.
- Several descriptors of one kind on one type stay distinct; the same entry is never listed twice;
  the subject's `TypeId` and the kind's `TypeId` are separate; both the `linkme` and the
  `inventory` backend are tested.
- A build without the `tooling` feature emits no catalog entry and runs no new code.

From #219, through #361:

- Each `#[handlers] impl Spec for T` block registers a `SpecImplDescriptor` with `T` as its
  subject. Two specs on one type give two entries, and `ComponentDescriptor` gains no field.

Decided by the owner (Q43–Q46, 2026-12-23):

- Spec supertraits are in v1.
- `Shape` is a new type, not `client::Capability`.
- The runtime contract lives in a new `upwell-spec` crate.
- The seam is proven here with a test extension. Once the API is final, one issue each is filed
  for upwell-rpc and upwell-http to implement their side.

Not in this plan:

- The rest of epic #360 (#362–#364): the prepared tooling index, the grouped wire projection and
  the CLI adoption. This plan ends at discovery.
- The `upwell::test::call_scope` helper of #219 (Flow 3). It needs an invocation context that
  stands alone, without an app, which does not exist yet. Until then a method with context
  parameters is tested inside an invocation (the test protocol's `TestSession::call`), and the
  panic message says so. The leftovers issue of this plan records it.
- TypeScript JSDoc output and duplicate-address errors at preparation time: both belong to the
  protocol (wasm bindings, mounts) and go into the upwell-rpc and upwell-http issues.

## Approach

### Crates

- **`crates/spec` (`upwell-spec`, new, published).** No dependencies. Holds `Operation`, `Shape`,
  `OpDescriptor`, `SpecDescriptor` and `CallableWith`. The facade re-exports it as `upwell::spec`.
  CI checks it for `wasm32-unknown-unknown` beside `upwell-client`.
- **`crates/macros-core/src/spec/`.** The trait-side expansion, one concern per file.
- **`crates/macros-core/src/methods/spec_impl/`.** The impl-side mode of `methods::expand`.
- **`crates/test-macros` (`upwell-test-macros`, new, `publish = false`, proc-macro).** Exports
  `#[test_spec]` and `#[test_handlers]`, built only on the public seam. Its runtime half is
  `crates/test-utils/src/protocol/spec/`: a call context, a registration unit and an in-memory
  transport that calls the registered routes.

### The protocol author's seam (frozen at 1.0)

```rust
// crates/macros-core/src/spec/extend.rs
pub struct SpecContext {
    pub trait_ident: Ident,
    pub paths: Paths,
    pub call_context: syn::Type,
    pub registration_ty: syn::Type,
    pub registration_ident: Ident,
    pub op_trait: Option<syn::Path>,
    pub docs: Vec<syn::Attribute>,
}

pub struct SpecOp {
    pub client: ClientMethod,
    pub shape: SpecShape,
    pub input: TokenStream,
    pub output: TokenStream,
    pub error: TokenStream,
    pub dispatch: TokenStream,
    pub route: TokenStream,
    pub op_impls: TokenStream,
}

#[non_exhaustive]
pub enum SpecShape { Unary, ServerStreaming, ClientStreaming, Bidi, Message }

pub trait ParseSpecMethod: Default {
    fn spec_context(&self, item: &ItemTrait, paths: &Paths) -> syn::Result<SpecProtocol>;
    fn parse_spec_method(&mut self, method: &mut TraitItemFn, cx: &SpecContext)
        -> syn::Result<Option<SpecOp>>;
    fn extra_client_tokens(&self, client_ident: &Ident, methods: &[ClientMethod], paths: &Paths)
        -> TokenStream { TokenStream::new() }
}

pub struct SpecProtocol {
    pub name: LitStr,
    pub call_context: syn::Type,
    pub registration_ty: syn::Type,
    pub registration_ident: Ident,
    pub op_trait: Option<syn::Path>,
}

pub fn expand<Ext>(args: SpecArgs<Ext>, item: ItemTrait, paths: &Paths) -> syn::Result<TokenStream>
where Ext: ParseKeyed + ParseSpecMethod;
```

`registration_ident` is the `<REGISTRATION>` part of `__UPWELL_<REGISTRATION>` (for example
`ROUTES`). `SpecShape` is the macro-side value; `From<Capability> for SpecShape` covers the four
call shapes, and a protocol sets `Message` itself. `dispatch` is the body of
`__upwell_call_<op>`; `route` is one element of the registration constant; `op_impls` are extra
impls on the marker.

### The runtime contract (`upwell-spec`)

```rust
#[non_exhaustive]
pub enum Shape { Unary, ServerStreaming, ClientStreaming, Bidi, Message }

pub trait Operation: 'static {
    const NAME: &'static str;
    const SHAPE: Shape;
    type Input;
    type Output;
    type Error;
}

pub struct OpDescriptor { pub name: &'static str, pub shape: Shape }

#[non_exhaustive]
pub struct SpecDescriptor {
    pub id: &'static str,
    pub version: &'static str,
    pub name: &'static str,
    pub protocol: &'static str,
    pub crate_name: &'static str,
    pub crate_version: &'static str,
    pub ops: &'static [OpDescriptor],
    pub extends: &'static [&'static SpecDescriptor],
}

pub trait CallableWith<C: ?Sized>: Operation {}
```

`SpecDescriptor` and `OpDescriptor` have a `#[doc(hidden)] pub const fn new(…)` for generated
code. `CallableWith` is a marker in v1: it states that `C` can carry the operation, so shared
client code can be written over a readable bound. A provided method can be added in 1.x.

### Generated output

For `#[spec] pub trait LedgerApi { async fn record(&self, tx: RecordTx) -> Result<Recorded, LedgerError>; }`:

- the trait, lowered, with `Sized + Send + Sync + 'static`;
- hidden default-bodied items on it: `const __UPWELL_SPEC: &'static SpecDescriptor`,
  `const __UPWELL_<REGISTRATION>: <registration_ty>` and
  `fn __upwell_call_record(&self, cx: &mut <call_context>, tx: RecordTx) -> impl Future + Send`.
  The two server items are under `#[cfg(feature = "server")]`;
- `pub mod ledger_api { pub struct Record; … pub const SPEC: SpecDescriptor; }`;
- `pub struct LedgerApiClient<C>(C)` with `new`, `transport` and the methods from
  `client::generate_client`, then the extension's `extra_client_tokens`, under
  `#[cfg(feature = "client")]`;
- `impl<C> CallableWith<C> for ledger_api::Record where C: <the ClientMethod's bounds>`.

The bounds of a `CallableWith` impl are the where-bounds `ClientMethod::build` already produces,
so the two cannot drift. `client.rs` exposes them through a new
`pub fn client_method_bounds(m: &ClientMethod, paths: &Paths) -> TokenStream`.

Parameters of a claimed method must be `ident: Type`; any other pattern is a spanned error.

### Supertraits (`#[spec(extends(HealthApi))] trait AdminApi: HealthApi`)

A macro cannot tell which supertrait is a spec, so `extends(…)` names them. Each named path must
also be in the supertrait list, or the error points at the key. Then:

- the descriptor's `extends` is `[<Self as HealthApi>::__UPWELL_SPEC]`;
- the client gets `pub fn health_api(&self) -> HealthApiClient<&C>`. For this, `upwell-client`
  gains forwarding impls of `Transport`, the four capabilities, `Encodes` and `Decodes` for `&C`;
- registration needs nothing: `impl AdminApi for T` requires `impl HealthApi for T`, and that
  block registers its own operations.

A spec named in `extends` must use the same protocol macro. Mixed protocols are not checked in v1.

### Feature gating

The gates are emitted as tokens, so they are evaluated in the spec crate. The check for a spec
crate without the features is a hidden item per feature, `#[deny(unexpected_cfgs)]` on a
`#[cfg(feature = "…")]` constant, which turns Cargo's check-cfg into an error that names the
missing feature. If that lint does not fire on the item's own `cfg`, the implementer reads the
`[features]` table of `CARGO_MANIFEST_DIR/Cargo.toml` at expansion instead, with no new
dependency. Either way a trybuild case locks the message.

### The descriptor catalog (#361)

One catalog for every kind, in the existing registration backend: a `linkme` slice, or an
`inventory` collection in hybrid builds. An entry names its subject, its kind and the descriptor.

```rust
// crates/core/src/descriptor/catalog.rs
pub struct DescriptorKind { pub name: &'static str, pub type_id: TypeId }
impl DescriptorKind { pub const fn of<D: UpwellDescriptor>(name: &'static str) -> Self; }

pub trait ErasedDescriptor: Send + Sync + 'static { fn as_any(&self) -> &dyn Any; }
impl<D: UpwellDescriptor> ErasedDescriptor for D { … }

#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct CatalogEntry {
    pub subject: TypeDescriptor,
    pub kind: DescriptorKind,
    pub descriptor: &'static dyn ErasedDescriptor,
    pub contributor: Option<ItemSource>,
}
impl CatalogEntry {
    pub const fn new<T: 'static, D: UpwellDescriptor>(subject: TypeDescriptor, kind: &'static str,
        descriptor: &'static D) -> Self;
    pub const fn contributed_at(self, source: ItemSource) -> Self;
    pub fn downcast<D: UpwellDescriptor>(&self) -> Option<&'static D>;
}

// crates/di/src/descriptors/catalog/  (re-exported as `upwell::catalog`)
pub fn entries() -> impl Iterator<Item = &'static CatalogEntry>;
pub fn of<T: 'static>() -> impl Iterator<Item = &'static CatalogEntry>;
pub fn lookup<T: 'static, D: UpwellDescriptor>() -> impl Iterator<Item = &'static D>;
```

- **Subject, kind and contributor are three things.** The subject is the type described, the kind
  is the descriptor's type, the contributor is where the entry was written.
- **Identity is the entry itself.** Each registration site is one static, so two descriptors of
  one kind on one type are two entries, and an entry cannot be found twice.
- **Feature boundary.** The types and accessors always exist. The macros emit entries only with
  the `tooling` feature, as they do for other tooling metadata, so other builds get no new linker
  entries. `of` and `lookup` scan the catalog; nothing on a dispatch path calls them, and no cache
  is built (that is #362).
- **Open to third parties.** A crate registers an entry for its own kind with the public
  `upwell::catalog::register!(subject = T, kind = "name", descriptor = &STATIC)` macro, which
  expands to the active backend. The manual path is `CatalogEntry::new` plus the backend's own
  attribute.
- **Producers in this plan:** `#[component]` (its `ComponentDescriptor`), `#[hook]` methods and
  `#[init]` factories, and spec impl blocks. Protocol kinds come with the protocol issues.

`SpecImplDescriptor` lives in `upwell-di` beside the other descriptors, so `upwell-spec` keeps no
dependencies:

```rust
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct SpecImplDescriptor {
    pub spec: &'static SpecDescriptor,
    pub subject: TypeDescriptor,
    pub source: Option<ItemSource>,
}
```

### The impl side (#219)

`methods::expand` learns a second mode when `item.trait_` is set. The seam is a new trait, so
`ParseMethod` stays as it is for inherent blocks:

```rust
// crates/macros-core/src/methods/spec_impl/extend.rs
pub struct ContextParam {
    pub arg: syn::PatType,
    pub from_call: TokenStream,
    pub from_ambient: TokenStream,
    pub assertion: TokenStream,
}

pub struct SpecImplProtocol {
    pub call_context: syn::Type,
    pub registration_ident: Ident,
    pub register: TokenStream,
}

pub trait ParseSpecImpl: Default {
    fn spec_impl(&mut self, item: &ItemImpl, paths: &Paths) -> syn::Result<SpecImplProtocol>;
    fn context_param(&mut self, arg: &syn::PatType, paths: &Paths)
        -> syn::Result<Option<ContextParam>>;
}
```

`context_param` is asked for every typed parameter, in order. `Some` makes it a context
parameter; once one is seen, a later `None` is the "context parameter before a spec parameter"
error. `from_call` resolves the value from the explicit call context (the variable is `cx`);
`from_ambient` resolves it from the ambient invocation and yields a `Result`; `assertion` is the
`di-check` item. `register` is the protocol's registration of
`<T as Spec>::__UPWELL_<REGISTRATION>` (its `linkme` or `inventory` entry); it takes provided
operations with it, since they are part of that constant.

For a method with context parameters the framework emits:

1. the trait method with the spec signature. It resolves each context parameter with
   `from_ambient` and, on an error, panics with the method name, the context parameter names and
   the advice to call it inside an invocation;
2. `fn __upwell_call_<op>` overriding the bridge. It resolves with `from_call` and uses no
   task-local;
3. `fn __upwell_impl_<op>` in a hidden inherent impl, holding the user's body and the full
   parameter list.

A method without context parameters is emitted unchanged. `#[init]`, recipes and `#[hook]` are
rejected in a spec impl block with a spanned error: they are not trait items.

`#[handlers]` stays one macro per protocol: `methods::expand` gets the bound
`Ext: ParseItem<ItemImpl> + ParseMethod + ParseSpecImpl + ToTokens`, and `NoExt` implements
`ParseSpecImpl` by rejecting a trait impl ("`#[methods]` does not accept a trait impl").

### Compatibility

Everything is additive except the new bound on `methods::expand`, which breaks an external
extension until it implements `ParseSpecImpl`. upwell-rpc and upwell-http pin upwell by git rev,
so they meet it when they move the rev. The PR body carries the migration note; `CHANGELOG.md` is
generated and is not edited.

### Order

One linear stack on `release/1.0.0`. #229 only needs #227, but it shares `spec/mod.rs` with #228,
so it sits above it. #361 needs nothing below it; it sits right under #219, its first consumer. Each branch builds and passes the gates alone.

## Rules check

- GENERAL-3, RUST-9 — macro failures are `syn::Error` with a span; `upwell-spec` has no fallible API.
- GENERAL-6 — `Shape` and `SpecShape` are enums.
- GENERAL-11 — two new workspace crates, and `upwell-di` gains `upwell-spec` as a dependency. `upwell-spec` is the owner's decision (Q46).
  `upwell-test-macros` is new and `publish = false`; `upwell-test-utils` gains `upwell-client` and
  `upwell-spec` as dependencies. Approving this plan approves those. No external dependency is added.
- GENERAL-14 — generated output carries no comments.
- GENERAL-15, RUST-1 — every new type and module gets a doc comment.
- GENERAL-16, `CLAUDE.md`: code organization — `spec/` and `methods/spec_impl/` are directory
  modules with one concern per file. `methods/mod.rs` is 375 lines: T6 moves the factory claims
  into `methods/factory.rs` before adding to it.
- GENERAL-18 — each task ships expansion tests, and from T2 on compile tests through the test
  extension; every diagnostic has a trybuild case.
- GENERAL-21 — public API change, decided: everything before 1.0 is breaking, and the migration
  note goes in the PR body.
- RUST-2, RUST-3, `CLAUDE.md`: test layout — non-leaf modules hold declarations only; tests in
  sibling `tests.rs`.
- RUST-13 — no `unsafe`; the super-client accessor uses `&C` forwarding impls for that reason.
- RUST-15 — `Shape`, `SpecShape` and `SpecDescriptor` are `#[non_exhaustive]`.
- RUST-16 — `Operation`, `CallableWith` and the descriptors can be implemented by hand; the
  macro is not the only path.
- `CLAUDE.md`: before every commit — `cargo fmt --all`, and
  `cargo clippy --workspace --all-targets --all-features` warning-free.
- `pr-size.md` — seven PRs, each 250–600 code lines by estimate; counts go in the PR bodies.
- `github-stacks.md` — the seven PRs are one `gh stack` on `release/1.0.0`.
- CI "Benchmarks lockfile is current" — T1 regenerates `benchmarks/Cargo.lock` for `upwell-spec`.

## Stacks

- **Stack 1**: base `release/1.0.0`
  1. `feat/spec/227/contract`: T1
  2. `feat/spec/228/lowering`: T2
  3. `feat/spec/229/ops`: T3
  4. `feat/spec/230/clients`: T4
  5. `feat/descriptors/361/catalog`: T5
  6. `feat/spec/219/impl`: T6
  7. `feat/spec/219/context-params`: T7

## Files to touch

- `Cargo.toml`, `Cargo.lock`, `benchmarks/Cargo.lock`, `src/lib.rs`, `.github/workflows/ci.yaml`
- `crates/spec/Cargo.toml`, `crates/spec/README.md`, `crates/spec/src/{lib.rs,operation.rs,shape.rs,descriptor.rs,callable.rs}`, `crates/spec/src/descriptor/tests.rs`
- `crates/macros-core/src/lib.rs`
- `crates/macros-core/src/spec/{mod.rs,args.rs,extend.rs,expand.rs,lower.rs,bridge.rs,supertraits.rs,ops.rs,descriptor.rs,client.rs,features.rs}` and a sibling `tests.rs` for each file with logic
- `crates/macros-core/src/client.rs` (`client_method_bounds`)
- `crates/macros-core/src/extend.rs` (`NoExt` impls)
- `crates/macros-core/src/methods/{mod.rs,factory.rs}`
- `crates/macros-core/src/methods/spec_impl/{mod.rs,extend.rs,classify.rs,split.rs,register.rs}` and sibling `tests.rs`
- `crates/core/src/descriptor/catalog.rs`, `crates/core/src/descriptor/catalog/tests.rs`, `crates/core/src/descriptor.rs`, `crates/core/src/lib.rs`
- `crates/di/src/descriptors/catalog/{mod.rs,registry.rs,register.rs,tests.rs}`, `crates/di/src/descriptors/spec_impl.rs`, `crates/di/src/descriptors/mod.rs`, `crates/di/src/lib.rs`, `crates/di/Cargo.toml`
- `crates/macros-core/src/catalog.rs` with `catalog/tests.rs`, and the emitters in `crates/macros-core/src/component/`, `hook.rs` and `methods/init.rs`
- `tests/descriptor_catalog.rs`, `tests/fixtures/descriptor-kind/` (the outside crate with its own kind)
- `crates/client/src/forward.rs`, `crates/client/src/forward/tests.rs`, `crates/client/src/lib.rs`
- `crates/test-macros/Cargo.toml`, `crates/test-macros/src/{lib.rs,spec.rs,handlers.rs}`
- `crates/test-utils/Cargo.toml`, `crates/test-utils/src/protocol/mod.rs`, `crates/test-utils/src/protocol/spec/{mod.rs,call.rs,routes.rs,transport.rs,tests.rs}`
- `tests/spec_*.rs`, `tests/ui.rs`, `tests/ui/spec/*.rs` with `.stderr`, `tests/ui/spec_impl/*.rs` with `.stderr`
- `tests/fixtures/spec-crate/` (a spec crate with `server` and `client` features, for the client-only, server-only and wasm builds)

## Open questions

None.

## Tasks

- [x] **T1 — The contract: `upwell-spec` and the macro seam** (#227; GENERAL-6, GENERAL-11,
  GENERAL-15, RUST-1, RUST-15, RUST-16) — done when: `cargo check -p upwell-spec --target wasm32-unknown-unknown --locked`,
  `cargo nextest run -p upwell-spec -p upwell-macros-core --all-features --locked` and
  `cargo metadata --manifest-path benchmarks/Cargo.toml --format-version 1 --locked` all pass
  - [x] **T1.1 — `upwell-spec` crate** — tier: junior; files: `crates/spec/**`, `Cargo.toml`,
    `Cargo.lock`, `benchmarks/Cargo.lock`, `src/lib.rs`, `.github/workflows/ci.yaml`;
    copy: `crates/client/Cargo.toml` for the manifest, the "Check upwell-client for wasm32" CI step
    for the new step; adds: exactly the items under "The runtime contract" above, with
    `#[derive(Clone, Copy, Debug, PartialEq, Eq)]` on `Shape` and `OpDescriptor`,
    `#[derive(Debug)]` on `SpecDescriptor`, `pub const fn new` on both descriptors taking the
    fields in declaration order, `[workspace.dependencies] upwell-spec = { path = "crates/spec", version = "0.20.0" }`,
    and in `src/lib.rs` a `pub mod spec { pub use upwell_spec::*; }` beside `pub mod client`;
    tests in `crates/spec/src/descriptor/tests.rs`: `new_keeps_every_field` (build a descriptor with
    two ops and one `extends` entry, assert each field), `operation_needs_no_serde` (a marker whose
    `Input` is a local type with no derives implements `Operation`);
    done when: `cargo check -p upwell-spec --target wasm32-unknown-unknown --locked` and
    `cargo nextest run -p upwell-spec --locked` pass, and the benchmarks lockfile check passes
  - [x] **T1.2 — `SpecArgs<Ext>`, `ParseSpecMethod`, `SpecContext`, `SpecProtocol`, `SpecOp`,
    `SpecShape`** — tier: standard; files: `crates/macros-core/src/spec/{mod.rs,args.rs,extend.rs}`,
    `crates/macros-core/src/spec/args/tests.rs`, `crates/macros-core/src/lib.rs`,
    `crates/macros-core/src/extend.rs`; copy: `methods/mod.rs` `MethodArgs` and its `Parse` impl,
    `methods/tests.rs` for the test style; adds: the signatures under "The protocol author's seam",
    `SpecArgs` with `id: Option<LitStr>`, `version: Option<LitStr>`, `name: Option<LitStr>`,
    `ops: Option<Ident>`, `default_codec: Option<syn::Path>`, `extends: Vec<syn::Path>`, `upwell`,
    `krate`, `ext`, a `paths(&self, default: Paths) -> Paths` like `MethodArgs::paths`,
    `impl From<Capability> for SpecShape`, `impl ParseSpecMethod for NoExt` that claims nothing and
    whose `spec_context` returns an error "`#[spec]` needs a protocol", and `pub mod spec` in `lib.rs`;
    tests: every common key parses; `extends(a::B, C)` gives two paths; an extension key reaches
    `parse_keyed`; `bogus = 1` gives "unknown argument `bogus`, expected one of: id, version, name,
    ops, default_codec, extends, upwell, crate" plus the extension's keys; `id = 3` is an error at
    the value; each `Capability` maps to its `SpecShape`;
    done when: `cargo nextest run -p upwell-macros-core --all-features --locked` passes
- [x] **T2 — Trait lowering, hidden bridges and supertraits** (#228; GENERAL-14, GENERAL-16,
  RUST-2) — tier: senior; depends on: T1; files: `crates/macros-core/src/spec/{mod.rs,expand.rs,lower.rs,bridge.rs,supertraits.rs}`
  with sibling `tests.rs`, `crates/test-macros/**`, `crates/test-utils/Cargo.toml`,
  `crates/test-utils/src/protocol/mod.rs`, `crates/test-utils/src/protocol/spec/**`, `Cargo.toml`,
  `Cargo.lock`, `tests/spec_lowering.rs`, `tests/ui.rs`, `tests/ui/spec/*`;
  done when: `cargo nextest run --workspace --all-features --locked --no-fail-fast` passes apart
  from the known `fish_registration_completes_direct_and_cargo_subcommand_forms`, and clippy is
  warning-free. Senior because the bridge shape decides whether #219 and a real router fit, and
  the test protocol's runtime half is designed here.
  It builds `spec::expand` up to the lowered trait: the per-method walk calling
  `parse_spec_method` once per `TraitItem::Fn`, lowering of claimed `async fn`, the added
  supertraits, the three hidden items (`__UPWELL_SPEC` may point at a placeholder descriptor until
  T3), the `ident: Type` parameter rule, and `extends` validation. It adds `upwell-test-macros`
  with `#[test_spec]` (claims every `async fn`, treats it as `Unary`) and the runtime half in
  `test-utils/src/protocol/spec/`: `TestSpecCall` (the call context, wrapping the request's
  `EntryScope<TestRequest>`), `TestOpRoute<T>` and `TestRoutes<T>` (the registration unit: op name
  plus an erased call fn). Tests: expansion tests per file; `tests/spec_lowering.rs` (a spec with
  a required op, a provided op and an unclaimed method compiles; the bridges are reachable through
  a renamed import and a re-export; a type implementing the trait by hand works); trybuild cases
  `non_send_impl` (error at the implementer's method), `param_pattern` (`(a, b): (u8, u8)`),
  `extends_not_supertrait`, `spec_without_protocol`
- [x] **T3 — The `ops` module, markers and descriptor** (#229; GENERAL-14, RUST-15) — tier: standard;
  depends on: T2; files: `crates/macros-core/src/spec/{ops.rs,descriptor.rs,expand.rs}` with sibling
  `tests.rs`, `crates/test-macros/src/spec.rs`, `tests/spec_ops.rs`, `tests/ui/spec/*`;
  done when: `cargo nextest run -p upwell-macros-core -p upwell --all-features --locked` passes
  and clippy is warning-free.
  `ops.rs` emits `pub mod <ops>` with one unit struct per claimed op (the method name in
  PascalCase, the method's docs forwarded), its `impl Operation` from `SpecOp::{input, output,
  error, shape}` and `SpecOp::op_impls`. `descriptor.rs` emits `pub const SPEC` in that module
  and points `__UPWELL_SPEC` at it: `id` defaults to the trait name in snake case, `version` to
  `"1"`, `name` to the trait name, `protocol` from `SpecProtocol::name`, crate name and version
  from `env!("CARGO_PKG_NAME")` and `env!("CARGO_PKG_VERSION")` emitted as tokens so they are the
  spec crate's, `extends` from T2's validated list. Two methods whose PascalCase names collide are
  a spanned error at the second. Tests: expansion tests for mixed claimed and unclaimed methods,
  a provided op, `ops = ledger_ops`; `tests/spec_ops.rs` asserts `NAME`, `SHAPE`, the associated
  types (through a generic fn bounded on them) and every `SPEC` field including `extends`, and
  that a marker's `Input` has no serde impl; trybuild `ops_collision`
- [x] **T4 — Clients, `CallableWith` and feature gating** (#230; GENERAL-16, RUST-13) —
  done when: `cargo nextest run --workspace --all-features --locked --no-fail-fast` passes apart
  from the known fish test, and in `tests/fixtures/spec-crate`
  `cargo check --no-default-features --features client`,
  `cargo check --no-default-features --features server` and
  `cargo check --no-default-features --features client --target wasm32-unknown-unknown` pass
  - [x] **T4.1 — `&C` forwarding impls in `upwell-client`** — tier: standard; depends on: T3;
    files: `crates/client/src/forward.rs`, `crates/client/src/forward/tests.rs`,
    `crates/client/src/lib.rs`; adds: `impl<C: Transport + ?Sized> Transport for &C`, and the same
    for `Unary`, `ServerStreaming`, `ClientStreaming`, `BidiStreaming`, `Encodes<T>` and
    `Decodes<T>`, each forwarding every associated type and method to `C`; tests: a recording
    transport called through `&C` sees the same path and request as through `C`, per capability;
    done when: `cargo nextest run -p upwell-client --all-features --locked` and
    `cargo check -p upwell-client --target wasm32-unknown-unknown --locked` pass
  - [x] **T4.2 — Client, `CallableWith` and gates in `spec::expand`** — tier: senior; depends on: T3;
    files: `crates/macros-core/src/spec/{client.rs,features.rs,expand.rs}` with sibling `tests.rs`,
    `crates/macros-core/src/client.rs`; adds: `pub fn client_method_bounds(m: &ClientMethod, paths: &Paths) -> TokenStream`
    in `client.rs`, the client struct with `new` and `transport`, the methods through
    `generate_client`, `extra_client_tokens`, one `CallableWith` impl per marker, the super-client
    accessors, and the `server` and `client` gates with the missing-feature check from "Feature
    gating"; done when: `cargo nextest run -p upwell-macros-core --all-features --locked` passes.
    Senior because the gates interact with the macro crate's own `client` feature
    (`generate_client` returns nothing without it) and the missing-feature mechanism is chosen here.
  - [x] **T4.3 — In-memory transport, fixture crate and tests** — tier: standard; depends on: T4.1,
    T4.2; files: `crates/test-utils/src/protocol/spec/transport.rs`, `crates/test-macros/src/spec.rs`,
    `tests/fixtures/spec-crate/**`, `tests/spec_client.rs`, `tests/ui.rs`, `tests/ui/spec/*`,
    `.github/workflows/ci.yaml`, `Cargo.toml`; adds: `TestTransport` implementing `Transport` and
    `Unary` with pass-through envelopes, the fixture crate (excluded from the workspace, with a
    path dependency on `upwell`), and a CI step running the three fixture checks; tests:
    a generic fn bounded on `ledger_api::Record: CallableWith<C>` compiles for `TestTransport`
    and fails for a transport without `Unary` (trybuild `callable_needs_capability`); the client
    of a spec with `extends` reaches the super-spec's op; the trait's docs are on the client
    (expansion test); trybuild `missing_features`; done when: the task's done-when passes
- [x] **T5 — The descriptor catalog** (#361; GENERAL-15, GENERAL-16, RUST-8, RUST-15) —
  done when: `cargo nextest run --workspace --all-features --locked --no-fail-fast` and the same
  with `--features hybrid-registry` in place of `--all-features` pass apart from the known fish
  test, `cargo check --workspace --no-default-features --locked` passes, and clippy is warning-free
  - [x] **T5.1 — Catalog types in `upwell-core`** — tier: standard; depends on: T4; files:
    `crates/core/src/descriptor/catalog.rs`, `crates/core/src/descriptor/catalog/tests.rs`,
    `crates/core/src/descriptor.rs`, `crates/core/src/lib.rs`; adds: `DescriptorKind`,
    `ErasedDescriptor` with its blanket impl, `CatalogEntry` with `new`, `contributed_at` and
    `downcast`, `impl UpwellDescriptor for CatalogEntry`, as written under "The descriptor
    catalog"; tests: `downcast` returns the descriptor for its own kind and `None` for another;
    two kinds over one subject have different `kind.type_id` and equal `subject.type_id`;
    `contributed_at` sets only `contributor`; done when: `cargo nextest run -p upwell-core --locked` passes
  - [x] **T5.2 — Registry, accessors and `register!` in `upwell-di`** — tier: senior;
    depends on: T5.1; files: `crates/di/src/descriptors/catalog/**`, `crates/di/src/descriptors/mod.rs`,
    `crates/di/src/lib.rs`, `src/lib.rs`, `crates/macros-core/src/catalog.rs` with `catalog/tests.rs`,
    `crates/macros-core/src/lib.rs`; copy: the `#[entry]` link-time registry in `crates/app/src/entry/`
    for a global registry on both backends, `crates/macros-core/src/backend.rs` `dual_backend`;
    adds: the catalog registry on both backends, `entries`, `of` and `lookup`, the exported
    `register!` macro, `pub mod catalog` in the facade, and
    `pub fn catalog_entry(subject: &TokenStream, kind: &str, descriptor: &TokenStream, paths: &Paths) -> TokenStream`
    in `macros-core`, which returns no tokens without the `tooling` feature; tests: entries
    registered with `register!` for one subject under two kinds, and twice under one kind, come
    back from `of` and `lookup` once each; a subject with no entry gives an empty iterator;
    done when: `cargo nextest run -p upwell-di -p upwell-macros-core --all-features --locked` passes,
    and again with `--features hybrid-registry`. Senior because it is public API over two link-time
    backends, and the `inventory` path must stay orphan-legal for a third-party kind.
  - [x] **T5.3 — Core producers, outside-crate fixture and acceptance tests** — tier: standard;
    depends on: T5.2; files: the emitters in `crates/macros-core/src/component/`,
    `crates/macros-core/src/hook.rs`, `crates/macros-core/src/methods/init.rs`,
    `tests/descriptor_catalog.rs`, `tests/fixtures/descriptor-kind/**`, `Cargo.toml`;
    adds: one `catalog_entry` call per component header, hook and factory; the fixture crate
    (a workspace member, `publish = false`) with its own `UpwellDescriptor` kind registered
    through `upwell::catalog::register!`; tests: a component with one hook and two fixture
    descriptors lists all four through `of::<T>()` with the expected kinds, and
    `lookup::<T, FixtureDescriptor>()` gives exactly the two; a second component's entries do
    not appear; without `tooling` the macro expansion contains no catalog item (expansion test);
    done when: the task's done-when passes
- [x] **T6 — `#[handlers] impl Spec for T`: plain impls and registration** (#219; GENERAL-16,
  `CLAUDE.md`: code organization) — tier: senior; depends on: T5; files:
  `crates/di/src/descriptors/spec_impl.rs`, `crates/di/src/descriptors/mod.rs`, `crates/di/Cargo.toml`,
  `crates/macros-core/src/methods/{mod.rs,factory.rs}`,
  `crates/macros-core/src/methods/spec_impl/{mod.rs,extend.rs,register.rs}` with sibling `tests.rs`,
  `crates/macros-core/src/extend.rs`, `crates/test-macros/src/{lib.rs,handlers.rs}`,
  `crates/test-utils/src/protocol/spec/{routes.rs,transport.rs,tests.rs}`, `tests/spec_impl.rs`,
  `tests/ui.rs`, `tests/ui/spec_impl/*`;
  done when: `cargo nextest run --workspace --all-features --locked --no-fail-fast` passes apart
  from the known fish test, and clippy is warning-free. Senior because it changes the shared
  expansion every protocol's `#[handlers]` runs through.
  It moves `FactoryMarker` and `FactoryClaims` to `methods/factory.rs` unchanged, adds
  `ParseSpecImpl` and `SpecImplProtocol` as written under "The impl side", branches
  `methods::expand` on `item.trait_`, emits the trait impl unchanged for methods without context
  parameters, emits `SpecImplProtocol::register`, and rejects `#[init]`, recipes and `#[hook]` in
  a trait impl. It adds `SpecImplDescriptor` and emits one catalog entry per spec impl block,
  with `<T as Spec>::__UPWELL_SPEC` as its `spec` and `T` as its subject. `#[test_handlers]` registers `<T as Spec>::__UPWELL_ROUTES` in a `linkme` slice
  that `TestTransport` dispatches from. Tests: a call through `LedgerApiClient<TestTransport>`
  reaches the impl, including a provided op that is not in the impl block; one type with two spec
  impls, an inherent `#[methods]` block and a `#[hook]` works, and
  `catalog::lookup::<T, SpecImplDescriptor>()` gives the two specs by id; trybuild `missing_op` and
  `wrong_type` (rustc's own errors), `init_in_spec_impl`, `methods_on_trait_impl`
- [x] **T7 — Context parameters** (#219; GENERAL-1, GENERAL-2, RUST-10) — tier: senior;
  depends on: T6; files: `crates/macros-core/src/methods/spec_impl/{classify.rs,split.rs,mod.rs}`
  with sibling `tests.rs`, `crates/test-macros/src/handlers.rs`,
  `crates/test-utils/src/protocol/spec/call.rs`, `tests/spec_context_params.rs`, `tests/ui.rs`,
  `tests/ui/spec_impl/*`;
  done when: `cargo nextest run --workspace --all-features --locked --no-fail-fast` passes apart
  from the known fish test, clippy is warning-free, and `cargo test --doc --workspace --all-features --locked` passes.
  Senior because the split has two resolution paths that must agree, and the panic is the one
  place a spec impl can fail at run time.
  `classify.rs` asks `context_param` for each typed parameter and enforces the order;
  `split.rs` emits the three pieces. `#[test_handlers]` treats `Inject(x): Inject<T>` and
  `#[context] x: T` as context parameters: `from_call` resolves through `TestSpecCall`,
  `from_ambient` through `upwell_di::context::Current`, and the assertion is the `Provided`
  bound today's field injection emits (`crates/macros-core/src/di.rs`). Tests: the same method
  gives the same result through the transport and through a direct call inside
  `TestSession::call`; a direct call outside an invocation panics with a message that contains
  the method name and each context parameter name (`#[should_panic(expected = …)]`); a method
  without context parameters expands unchanged; trybuild `context_before_spec_param`,
  `context_not_injectable` (a type error at the parameter) and, with `di-check`,
  `context_not_provided`
- [ ] **Review** — `workflow:review` passes on the whole change

## Deviations

- **T1, review gate (2026-12-23).** The signatures written under Approach changed:
  - `SpecDescriptor::new` takes only `id`; `version`, `name`, `protocol`,
    `defined_in(crate_name, crate_version)`, `ops` and `extends` are `const fn` setters. Neither
    it nor `OpDescriptor::new` is `#[doc(hidden)]`: both are the documented hand-written path.
  - `OpDescriptor`, `SpecArgs`, `SpecContext`, `SpecOp` and `SpecProtocol` are `#[non_exhaustive]`
    (gate row F23, decided for the owner). A protocol builds them with
    `SpecProtocol::new(name, call_context, (registration_ident, registration_ty))` +
    `with_op_trait`, and `SpecOp::new(client, shape)` + `with_input`, `with_output`, `with_error`,
    `with_dispatch`, `with_route`, `with_op_impls`. `SpecOp::new` defaults input and output to
    `()`, the error to `::core::convert::Infallible`, and the rest to empty tokens.
  - `SpecContext` holds `protocol: SpecProtocol` in place of the four copied fields, gains
    `default_codec: Option<syn::Path>`, and is built with
    `SpecContext::new(trait_ident, paths, protocol)` + `with_default_codec`, `with_docs`.
  - `SpecArgs` rejects a repeated key, a path repeated in `extends(..)` and a missing comma.
- **Deferred from the T1 gate (F13).** `SpecShape` mirrors `upwell_spec::Shape`; T3 adds the
  conversion and a test that maps every `SpecShape` to the emitted `Shape` path.
- **T2, review gate (2026-12-23).** Added to what Approach describes:
  - `spec::expand` rejects, each with a spanned error: a parameter named `cx` or `r#cx`,
    `impl Trait` in a parameter type or in the return type, an `unsafe` or `extern` operation,
    `#[cfg_attr]` on an operation (plain `#[cfg]` is repeated on its bridge and route), `#[cfg]`
    or `#[cfg_attr]` on a parameter or the receiver, and a protocol whose registration ident is
    `SPEC` (it would collide with `__UPWELL_SPEC`).
  - New shared helpers: `upwell_macros_core::spec::bridge_ident(op: &Ident) -> Ident` (the
    `__upwell_call_<op>` name, for a protocol's route), `upwell_macros_core::attr::output_type`,
    `attr::attrs_named` (crate-private) and
    `upwell_test_utils::protocol::spec::with_call(name, check)`.
  - `bridge::add_items` takes the claimed operations by value.
- **Deferred from the T2 gate (F33).** `crates/macros-core/src/attr.rs` is about 800 lines;
  splitting its type readers into `attr/types.rs` goes into the issue of deferred findings.
- **T3, `extends` (owner's answer to Q47, 2026-12-23).** The module-level `SPEC` holds the full
  `extends` list, as the trait constant does. A module constant has no `Self`, so
  `<Self as HealthApi>::__UPWELL_SPEC` cannot be written there. `#[spec]` therefore also emits,
  beside the trait and with the trait's visibility, a hidden constant with the trait's own name
  (traits and constants live in different namespaces, so one `use` brings both):
  `#[doc(hidden)] #[allow(non_upper_case_globals)] pub const HealthApi: &'static SpecDescriptor
  = &health_api::SPEC;`. The path written in `extends(path::HealthApi)` is then emitted as an
  expression in the child's `SPEC`: `.extends(&[path::HealthApi])`. The trait's `__UPWELL_SPEC`
  points at the module's `SPEC`. A spec trait's name is thereby taken in the value namespace of
  its module too.
- **T3 gate (feat/spec/229/ops), changes to the seam and to what a spec accepts.**
  - `SpecProtocol::op_trait` and `with_op_trait` are removed (owner's Q48, left to the lead): no
    code read them. A protocol with a trait for its markers implements it through
    `SpecOp::with_op_impls`.
  - The module's `SPEC` names no `upwell` path. The module declares a hidden
    `trait __UpwellDescribed { type Ty; const VALUE: Self::Ty; }`, implemented for the hidden
    `__UpwellSpec` beside the spec trait, and `SPEC` is `<__UpwellSpec as __UpwellDescribed>::VALUE`.
    `SPEC` stays a `SpecDescriptor` value. A relative or block-local `upwell = ..` root thereby works.
  - An operation's input, output and error types may not use `Self` (also `Self::X`,
    `<Self as T>::X`) and may not borrow (only `'static`; `fn(&str)` and `Box<dyn Fn(&str)>` are
    refused too, stricter than rustc). They must be at least as visible as the trait; the E0446 of
    a less visible one points at the user's type.
  - New spanned errors: a trait whose snake-case name cannot name a module, a module that would
    have the trait's name, a marker named `SPEC`, `__UpwellSpec` or `__UpwellDescribed`.
  - The module and the hidden constant take the trait's visibility. Markers carry a generated
    plain doc line, not the method's docs; `ClaimedOp::docs` is gone.
  - Internal: `SpecIdentity::from_args(&mut SpecArgs<Ext>, &ItemTrait)` replaces `new`; new modules
    `spec/names.rs` (`marker_ident`, `module_ident`, `markers`), `spec/scope.rs`
    (`inner_visibility`) and `spec/types.rs` (`associated_type`); shared test fixtures
    `ledger_context()` and `claimed(method, describe)` in `spec/extend/tests.rs`.
- **Deferred at the T3 gate, for the issue of deferred findings:** F30 (`ops/tests.rs`: `starts_as`
  clones a token stream it could take by value) and F31 (`ops/tests.rs`: missing blank line before
  an `assert_eq!`).
- **T4, the super-client accessor (owner's answer to Q50, 2026-12-24).** The `&C` forwarding impls
  of "Supertraits" cannot be written: the capability traits bound their methods with
  `where Self: Encodes<..> + Decodes<..>`, and a blanket `Encodes<T> for &C` overlaps the
  `FormatTransport` impl. Step T4.1 and `crates/client/src/forward.rs` are dropped; T4.1 is ticked
  as replaced by the following, and `upwell-client` is unchanged. The RUST-13 line of the rules
  check now holds through `Borrow`, still without `unsafe`.
  - A spec client is `<Trait>Client<C, H = C>(H, PhantomData<fn() -> C>)` with its methods under
    `impl<C, H: Borrow<C>>`. `new(transport: C)` exists for `H = C` only, so `C` is inferred;
    `transport(&self) -> &C` borrows from the holder; a hidden `__upwell_over(holder: H)` builds
    the borrowed form.
  - For `extends(path::HealthApi)` the client gets
    `pub fn health_api(&self) -> path::HealthApiClient<C, &C>`. The client type is found by name
    beside the written path, so a spec extended under another name needs its client imported
    under the matching name (`HealthApi as Probe`, `HealthApiClient as ProbeClient`).
  - `generate_client` keeps its output for non-spec clients (`self.0`); only the spec path uses
    the holder (crate-private `ClientForm::{Field, Holder}`). In a spec, a protocol's
    `override_body` and `extra_client_tokens` write `self.transport()` and
    `impl<C, H: Borrow<C>> Client<C, H>`.
  - An operation named `new`, `transport`, `__upwell_over` or like an accessor is a spanned error.
  - `crates/macros-core/src/client.rs` is split into `client/{mod,method,generate,form}.rs`.
- **T4, where the spec tests live.** The `server` and `client` gates are evaluated in the crate
  that writes the spec, and the published `upwell` package declares neither feature. The spec
  tests (`spec_lowering.rs`, `spec_ops.rs`, `spec_client.rs`, `ui/spec/*`) therefore live in the
  unpublished `crates/test-macros` package, which has both features by default and
  `required-features` on the targets that need them. Only `tests/ui/spec_features/missing_features`
  stays in the root package, because it needs a package without the features. The new
  `upwell-test-macros::ui` binary is treated like `upwell::ui` in `.config/nextest.toml` and
  `just test-ui`. `upwell-test-utils` gains an optional `upwell-client` dependency under `app` for
  `TestTransport`.
- **T4, the missing-feature check.** The `#[deny(unexpected_cfgs)]` item works; the `Cargo.toml`
  fallback was not needed. All gates carry the span of the trait's name.
- **T4, changes from the review gate.** The holder parameter of a spec client is named
  `__UpwellHolder`, not `H`, so a user type named `H` in an operation is not shadowed; protocol
  impls are written `impl<C, __UpwellHolder: ::core::borrow::Borrow<C>> Client<C, __UpwellHolder>`.
  Accessors exist in two blocks, `impl<C> Client<C>` (returns `XClient<C, &C>`) and
  `impl<'t, C> Client<C, &'t C>` (returns `XClient<C, &'t C>`), so the client of a nested accessor
  can be kept in a variable. A client over any other holder (such as `Arc<C>`, built through
  `__upwell_over`) has the operations and `transport()` but no accessors; it builds a borrowed
  client from `transport()` first. `ClientMethod::build` returns `MethodParts`. CI runs
  `cargo test -p upwell-test-macros --no-default-features --locked`. The branch has 1153 added
  code lines, about 300 of them the moved body of `client.rs`; it stays one pull request.
- **T5.1, `CatalogEntry::new` without the subject type parameter.** The approach writes
  `new<T: 'static, D: UpwellDescriptor>(subject, kind, descriptor)`. `T` was used nowhere, forced
  callers to write `new::<Subject, _>(..)` and could disagree with the `subject` given. The
  signature is `new<D: UpwellDescriptor>(subject: TypeDescriptor, kind: &'static str,
  descriptor: &'static D)`. `CatalogEntry` has a hand-written `Debug` (subject, kind,
  contributor), `DescriptorKind` derives `Debug`, and the three types are re-exported at the root
  of `upwell-core`.
- **T5.2, the registry.** `upwell-di` owns both halves of the catalog: the `linkme` slice
  `CATALOG` and the `inventory` collection of `DescriptorFor<Catalog, CatalogEntry>`, where
  `Catalog` is a type of `upwell-di`, so a registering crate implements nothing. `entries()` reads
  both halves in every build, because the proc macros choose a backend for the host and
  `upwell-di` for the target. `catalog_entry` emits a call of the hidden
  `upwell::catalog::__submit!` instead of `dual_backend` tokens, for the same reason.
  `register!` registers whatever the features; only the framework's own macros depend on
  `tooling`. `of` and `lookup` also take `?Sized` subjects. `upwell-di` gains the marker feature
  `hybrid-registry`, which the facade's `hybrid-registry` forwards to.
- **T5.3, the producers.** Kinds are named `component`, `hook` and `factory`. Only `#[init]`
  factories are catalogued, as the approach lists; the default field-injection factory and the
  `#[replace]`, `#[transition]` and `#[hot_update]` recipes are not. With `tooling`, a hook or
  factory literal is written once as a constant that the registration and the entry share
  (crate-private `catalog::Catalogued`); without it the registration keeps the inline literal.
  `ComponentDescriptor` implements `UpwellDescriptor` (`crates/di/src/descriptors/component/mod.rs`,
  a file the step did not name). The contributor of a hook or factory entry is the type in the
  `impl` header. The acceptance test has `required-features = ["tooling"]`.
- **T5, gate changes.** The catalog is the sibling module `crates/core/src/catalog.rs`, not a
  child of `descriptor.rs`. `catalog_entry` and `Catalogued::new` take the subject's name as its
  own argument (the last path segment), since `stringify!` of a type path prints
  `self :: Ledger`; `register!` names a subject as it is written. `hook.rs` is split into
  `hook/{mod,parse,generate}.rs`, and hooks and `#[init]` factories register through one
  `inject::registrations::register_catalogued`. CI runs the catalog tests with default features
  in the `wasm-client` job, because `--all-features` always selects `inventory`.
- **T6, the seam.** `SpecImplProtocol` holds `call_context` and `register` only: no framework
  code would read `registration_ident`, so the public helper `spec::registration_const_ident`
  replaces it. `SpecImplProtocol` and `ContextParam` are `#[non_exhaustive]` with constructors
  (`new`, `with_assertion`). `context_param` has the default body `Ok(None)`; `spec_impl` is
  required, so each macro words its own rejection. A trait impl runs only `ParseSpecImpl`, not
  `ParseItem`, `ParseMethod` or `ToTokens`. Until T7 a `Some` from `context_param` is a spanned
  error ("context parameters are not supported in a spec impl yet").
- **T6, output.** The block is emitted unchanged, followed by one `const _: () = { .. };` under
  `#[cfg(not(target_family = "wasm"))]` that holds the protocol's registration and, with
  `tooling`, the catalog entry of kind `spec_impl`; the block's own `#[cfg]`s are repeated on it.
  `#[init]`, `#[replace]`, `#[transition]`, `#[hot_update]` and `#[hook]` give one spanned error
  each; a generic impl block and a `factory_slice` argument are rejected too.
  `SpecImplDescriptor { spec, subject, source }` is `#[non_exhaustive]` and re-exported as
  `upwell::SpecImplDescriptor`.
- **T6, files and the test protocol.** The running tests and compile-fail cases live in
  `crates/test-macros/tests/`, not the root `tests/`. Extra files: `spec_impl/markers.rs` and
  `spec_impl/expand.rs`, `test-utils` `spec/{registry,dispatch}.rs`. `SPEC_IMPLS` always uses
  `linkme`. The test protocol's `Status` is `()` instead of `Infallible` and route replies are
  `TestAnswer`. `upwell-test-macros` gains the feature `tooling` and the `[[test]] spec_impl`.
  The branch adds about 1040 code lines, about 140 of them the factory markers moved from
  `methods/mod.rs` to `methods/factory.rs`; it stays one pull request.
- **T6, the gate.** `ContextParam::new(arg, ContextResolution { from_call, from_ambient })`
  names the two streams. A trait impl reports the misplaced-marker errors together with a
  failed registration. The test transport answers `TestDispatchError::AmbiguousPath` when two
  routes of one type share a path, and a test covers `TestDispatchError::Scope`.
  `methods/mod.rs` holds declarations and re-exports only: its code moved to
  `methods/{args,expand,self_ty}.rs`, and `errors::combine_errors` folds diagnostics for
  `methods` and `when`. Measured against the catalog branch the pull request is 1362 added and
  458 deleted code lines, about 375 of the added ones the moved body of `methods/mod.rs`.
  Deferred: `when/mod.rs` still holds implementation (fixed in the tidying pass on the top
  branch).
- **T7, the seam.** The signatures are T6's; their contract is now documented. `from_call` is
  an expression that yields the value, may `.await` and sees `cx: &mut CallContext`;
  `from_ambient` yields a `Result` whose error implements `std::error::Error`. The bridge
  returns the operation's own type, so a failed `from_call` has no return channel: the protocol
  records the failure in its call context and awaits a future that never completes, and its
  dispatcher races the route against that record (`TestDispatchError::Context` in the test
  protocol). Whether the bridge gets a typed return channel instead is open with the owner
  (Q51). An overriding bridge does not run `SpecOp::with_dispatch`: decoding and encoding
  belong in the route.
- **T7, output.** The hidden body is named `__upwell_impl_<spec path>__<op>`, not
  `__upwell_impl_<op>`, so two specs with the same operation name on one type do not clash.
  The ambient failure panics in one hidden function, `upwell_di::context::direct_call_failed`
  (re-exported in `src/context.rs`), which keeps the error's source chain. A method with
  context parameters must be `async`, take `&self` and have no `#[cfg]` on a parameter; a
  rejected block keeps the spec's signatures with stub bodies. Every misplaced context
  parameter and every failed registration check is reported, not only the first.
- **T7, outside the macro.** `Current::get` and `Scoped::get` are `fn -> impl Future + Send`
  instead of `async fn`, so a context parameter such as `Arc<dyn Trait>` compiles; callers are
  unchanged. The `di-check` assertion of `#[entry]` moved to the public
  `upwell_macros_core::di::assert_parameters` and is shared. The test dispatcher runs each
  route inside the invocation context. The test protocol gains `Inject<H>`, and
  `upwell-test-macros` the `[[test]] spec_context_params`; the extra compile-fail case
  `context_non_send_body` is added. Measured: 915 added and 144 deleted code lines.
- **T7, the gate.** This replaces the body's form in "T7, output" and the "hidden inherent
  impl" of "The impl side". A block with context parameters becomes one `const _: () = { .. };`
  that holds a block-local hidden trait `__UpwellBodies: <spec>` with one
  `__upwell_impl_<op>` per split method, its impl for the type (the methods as written), the
  spec impl (trait methods and bridges) and the assertions. The body is therefore outside the
  type's namespace: a type of another crate can implement a local spec with context
  parameters, two blocks never clash, and `Self::Type` and the spec's other operations work in
  the body. The block's `cfg` and lint attributes move to the `const _`. `cfg_attr` on a method
  with context parameters is an error. The bridge's signature comes from one
  `spec::bridge::bridge_signature`. In the test protocol a context parameter that does not
  resolve while no dispatcher listens panics with the error. The tidying pass moved the code of
  `when/mod.rs` to `when/attr.rs`. Not fixed, for the issue: a `#[cfg_attr(.., cfg(..))]` on
  the block itself is not repeated on the registration (from T6).
- **Q51, answered by the owner.** The bridge keeps returning the operation's own type for now,
  and an issue records the typed return channel to decide before 1.0. The owner's concern: a
  typed channel can end as `Result<Result<T, AppError>, Refusal>` for an operation that itself
  returns a `Result`.
