# Spec seam hardening before the 1.0 freeze

**Branch:** refactor/spec/seam/op-contract
**Issue:** #218, #219, #361 (epic #515)

## Goal

The Fable and Opus reviews of the spec core stack (#545–#551) found about twenty places where the
public seam is cheap to change now and breaking, or impossible, to change after 1.0. The owner
decided all of them are done (Q54), and that this plan starts only after the spec core stack has
merged. This plan makes those changes as four stacked pull requests on `release/1.0.0`, before
upwell-rpc and upwell-http build on the seam.

The eight confirmed bugs of the same reviews are not part of this plan: they are fixed in their
owning branches (#546, #550) before that stack merges (Q53).

## Acceptance criteria

Operation contract (T1):

- A protocol can claim an operation that has no client method: no client method and no
  `CallableWith` impl are emitted for it, and the marker, bridge, route and descriptor entry are.
- `SpecOp` cannot be built without its input, output and error types, and they are `syn::Type`.
- `ClientMethod` is `#[non_exhaustive]` and built with a constructor and setters; no code in the
  repository writes its struct literal outside `macros-core`.
- `default_codec` is no longer a framework argument: `#[spec(default_codec = ..)]` is an "unknown
  argument" error unless the protocol's extension parses the key.
- `ParseSpecMethod::spec_context` takes `&mut self`, and `extra_client_tokens` receives the
  `SpecContext`.
- A protocol names the call context and a marker through exported functions
  (`spec::call_context_ident()`, `SpecContext::marker_path(..)`), and the marker is no longer
  imported by bare name into the protocol's tokens: a spec with operations named `send`, `ok` and
  `some` compiles with a protocol whose `op_impls` use `Send`, `Ok` and `Some`.
- Markers derive `Clone`, `Copy` and `Debug`.
- `Operation` has `const SPEC: &'static SpecDescriptor`, and `SpecDescriptor` and `OpDescriptor`
  document and implement identity (`PartialEq`, `Eq` on id and version for a spec).
- `DescriptorKind` is `#[non_exhaustive]`.

Client surface (T2):

- A protocol renders an extra client method, and writes one `override_body`, that works in both
  client forms: the body names the transport through one binding the assembly provides, and a
  public renderer emits the holder form. A test protocol method with a `_with_headers`-style
  sibling compiles and is callable on a client an `extends` accessor returns.
- The framework methods of a spec client other than `new` live on a trait (`upwell::spec::SpecClient`),
  so operations named `transport` are accepted and the inherent namespace holds only `new` and the
  operations.
- `CallableWith` is sealed through a hidden supertrait the macro implements, and its docs say
  what it does and does not allow. A provided method can then be added in 1.x.
- A spec client is `Clone` when its holder is, and has a documented public constructor for a
  shared or borrowed transport.
- `#[deprecated]` on an operation reaches its client method; on the trait, the client type.
- The test protocol maps `#[shape(..)]` to the matching capability and `TestTransport` implements
  the streaming capabilities, so a client method of every shape is compiled and called; a client
  call future is asserted `Send` for an owning client and for one an accessor returns.
- An operation whose shape and client capability disagree is a spanned error.
- Docs state: the alias import for `extends` under `#[cfg(feature = "client")]`, feature forwarding
  for a cross-crate `extends`, that the missing-feature check is a lint (and when it is silent),
  and that the ops module can shadow a crate of the same name (`ops = ..`).

Catalog (T3):

- The kind name of a descriptor comes from `UpwellDescriptor::KIND`; `register!` and
  `CatalogEntry::new` take no kind name.
- A catalog entry's contributor is its own type (location and module path), and a hook or factory
  entry points at its method; three entries of one impl block have three different contributors.
- `upwell::catalog` documents that generated entries exist only with `tooling`, and exposes
  `catalog::GENERATED: bool`.

Impl-side checks (T4):

- `#[handlers]` on an impl of a trait that is not a spec, on a spec of another protocol, or on a
  spec whose crate lacks the `server` feature gives an error that names the cause, at the trait
  path, with and without `tooling`. Three UI cases pin the messages.
- With the catalog on, a check lists every implementation of an extending spec whose type has no
  registered implementation of an extended spec; a test shows it for a forgotten `#[handlers]`.
- A spec trait with `pub(crate)`, `pub(super)` and `pub(in path)` visibility is compiled and its
  marker and `SPEC` used from the parent module; `extends(..)` naming a non-spec trait and a
  private type in a multi-parameter operation have UI cases.

All: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features`, the
nextest run, `just test-ui`, doctests, the no-default-features and wasm32 checks pass on each
branch.

## Approach

Four branches in one new GitHub stack on `release/1.0.0`, which then holds the merged spec core,
one per area, each within the 500–1000 code-line guideline and each through its own review gate.

### T1 — the operation contract (`crates/macros-core/src/spec/`, `crates/spec`)

- `SpecOp::new(shape: SpecShape, types: OpTypes)` with `OpTypes { input: Type, output: Type, error: Type }`
  (`OpTypes::new(input, output, error)`); `SpecOp::with_client(ClientMethod)`; the field becomes
  `client: Option<ClientMethod>`. `with_input`/`with_output`/`with_error` are removed.
  `spec/client.rs` skips the method and the `CallableWith` impl for `None`.
- `ClientMethod::new(ident, path: impl Into<String>, capability, response: Type)` plus one
  `with_*` setter per remaining field; `#[non_exhaustive]`. Fields stay public for reading.
- `SpecArgs` and `SpecContext` lose `default_codec`; the key falls through to the extension's
  `ParseKeyed`, as every other protocol key does. The test protocol gains a parsed key of its own
  to prove the path.
- `ParseSpecMethod`: `fn spec_context(&mut self, item: &ItemTrait, paths: &Paths)`,
  `fn extra_client_tokens(&self, cx: &SpecContext, client_ident: &Ident, methods: &[ClientMethod])`
  (paths come from `cx`).
- `pub fn call_context_ident() -> Ident` in `spec` (the name stays `cx`); the test protocol uses it.
- `SpecContext` carries the ops module ident; `pub fn marker_path(&self, op: &Ident) -> syn::Result<Path>`
  gives `module::Marker`. The `use module::Marker;` in the `const _` around `op_impls` is removed;
  the `const _` stays as the scope. `marker_ident` stays public.
- Markers: `#[derive(Clone, Copy, Debug)]`.
- `Operation::SPEC`; `impl PartialEq for SpecDescriptor` comparing `id` and `version`, documented
  as the identity of a spec; `Eq`.
- `DescriptorKind`: `#[non_exhaustive]` (its constructor `of` already exists).

### T2 — the client surface (`crates/macros-core/src/client/`, `spec/client.rs`, `spec/accessors.rs`)

- The assembly binds the transport once at the top of every generated method body,
  `let __upwell_transport: &C = <form expression>;`, in both forms. `override_body` and
  `request_builder` are documented against that name. `pub enum ClientForm { Field, Holder }`
  becomes public and `client_method_tokens(m, form, paths)` takes it;
  `pub fn spec_client_impl(client_ident, methods, paths) -> Option<TokenStream>` emits the holder
  block for extra methods.
- `upwell_spec::SpecClient<C>`: `fn transport(&self) -> &C` and `fn over(holder: Self::Holder) -> Self`
  with `type Holder: Borrow<C>`; the generated client implements it. The inherent `transport` and
  the hidden `__upwell_over` are removed; accessors call `SpecClient::over`. `CLIENT_METHODS`
  shrinks to `["new"]` plus the accessor names.
- `CallableWith<C>: Operation + sealed::Sealed<C>` where `sealed` is a `#[doc(hidden)] pub mod __private`
  of `upwell-spec`; the macro emits the `Sealed` impl with the same bounds. Doc: it asserts that
  `C` can carry the operation and does not by itself make the client method callable in generic
  code.
- `impl<C, H: Clone> Clone for XClient<C, H>` written out; `over` is the documented constructor
  for `Arc<T>` and `&T` holders.
- `ClaimedOp` keeps `deprecated` attributes beside `doc` and `cfg`; generated uses get
  `#[allow(deprecated)]`.
- Test protocol: `#[shape(..)]` selects the `Capability`; `TestTransport` implements
  `ServerStreaming`, `ClientStreaming` and `BidiStreaming` over in-memory streams.
- `spec/expand.rs`: an operation whose `SpecShape` is one of the four call shapes and whose client
  capability differs is an error at the operation.

### T3 — the catalog (`crates/core/src/catalog.rs`, `crates/di/src/descriptors/catalog/`, `crates/macros-core/src/catalog.rs`)

- `UpwellDescriptor` gains `const KIND: &'static str;` (required). Framework kinds keep their
  names; the docs tell third parties to prefix theirs with the crate name.
  `DescriptorKind::of::<D>()` reads it; `CatalogEntry::new(subject, descriptor)`;
  `register!(subject = T, descriptor = &STATIC)`.
- `pub struct Contributor { location: SourceLocation, module_path: &'static str }`
  (`#[non_exhaustive]`, constructor) replaces `Option<ItemSource>` in `CatalogEntry`.
  `catalog_entry` / `Catalogued::new` take the contributor span separately: hooks and `#[init]`
  factories pass the method's span; components keep the type's.
- `pub const GENERATED: bool` in `upwell_di::catalog`, set from a `tooling` feature of `upwell-di`
  that the facade's `tooling` enables, and the module docs explain it.

### T4 — impl-side checks (`crates/macros-core/src/methods/spec_impl/`, `spec/bridge.rs`, `crates/di`)

- `#[spec]` emits, ungated, hidden `const __UPWELL_SERVER: bool = cfg!(feature = "server")` beside
  `__UPWELL_SPEC`, which also becomes ungated (it is a `const` reference; no cost).
- `SpecImplProtocol::new(name: LitStr, call_context, register)` gains the protocol name.
  `register::items` emits before the protocol's tokens, spanned at the trait path and independent
  of `tooling`: a use of `<T as Spec>::__UPWELL_SPEC` typed `&'static SpecDescriptor`; a `const`
  assertion that its `protocol` equals the name ("`Spec` is a spec of the protocol `x`, not `y`");
  a `const` assertion on `__UPWELL_SERVER` ("enable the `server` feature of the crate that defines
  `Spec`"). `#[diagnostic::on_unimplemented]` is not available for a missing associated constant,
  so the non-spec case is pinned as the UI snapshot of the first use, spanned at the trait path,
  and the `ParseSpecImpl` docs name the causes.
- `upwell_di::catalog::missing_extended_impls() -> Vec<MissingExtendedImpl>` (subject, spec,
  extended spec), computed from the `spec_impl` entries; the test protocol's server calls it at
  start and the docs tell protocols to.
- Compiled visibility cases and the two UI cases listed in the criteria.

### Compatibility

Everything is breaking for protocol macro crates, none of which uses the seam yet. No version
decision: everything on `release/1.0.0` is breaking. Each pull request body lists its changes for
the upwell-rpc and upwell-http issues that follow.

### Order

T1 first: T2 and T4 build on its `SpecOp`, `SpecContext` and descriptor changes. T3 touches other
files and could run beside T1, but it is stacked after T2 so that the stack stays linear.

## Rules check

- GENERAL-11 — no dependency is added or removed. `upwell-di` gains a feature `tooling`
  (T3); the owner approved it (Q55).
- GENERAL-15 — every new type (`OpTypes`, `Contributor`, `SpecClient`, `MissingExtendedImpl`) has
  a doc comment.
- GENERAL-16 — `spec/extend.rs` (306 lines) grows: T1 splits it into `extend/{context,op,protocol}.rs`.
- GENERAL-18 — each criterion has a test named in its task.
- GENERAL-21 — breaking changes to the seam; decided by the owner in Q54, migration notes go in
  the pull request bodies.
- RUST-15 — new public structs are `#[non_exhaustive]` with constructors; `ClientMethod` and
  `DescriptorKind` become so.
- RUST-16 — a hand-written path stays beside every macro: `register!`, `SpecClient::over`.
- CLAUDE.md: tests in sibling `tests.rs`; no comments in function bodies; CHANGELOG untouched.

## Stacks

- **Stack 1**: base `release/1.0.0`
  1. `refactor/spec/seam/op-contract`: T1
  2. `refactor/spec/seam/client-surface`: T2
  3. `refactor/descriptors/361/catalog-kind`: T3
  4. `feat/spec/219/impl-checks`: T4

## Files to touch

- `crates/spec/src/{operation,descriptor,callable,lib}.rs`, new `crates/spec/src/client.rs`
- `crates/macros-core/src/spec/{extend,args,ops,names,client,accessors,expand,operation,bridge,descriptor}.rs` and their `tests.rs`
- `crates/macros-core/src/client/{method,generate,form,mod}.rs`
- `crates/macros-core/src/methods/spec_impl/{extend,register}.rs`
- `crates/macros-core/src/{catalog.rs,hook/generate.rs,methods/init.rs,component.rs,inject/registrations.rs}`
- `crates/core/src/{catalog,descriptor}.rs`, `crates/di/src/descriptors/catalog/`, `crates/di/Cargo.toml`, `Cargo.toml`
- `crates/test-macros/src/{spec,handlers}.rs`, `crates/test-macros/tests/`, `crates/test-utils/src/protocol/spec/`
- `tests/descriptor_catalog.rs`, `tests/fixtures/`, `tests/ui/`

## Open questions

- **May `upwell-di` gain a `tooling` feature, enabled by the facade's `tooling`, so that `catalog::GENERATED` can say whether generated entries exist?** (owner) Answered: Yes, add the feature and the constant (Q55).

## Tasks

- [x] **T1 — The operation contract** (GENERAL-16, GENERAL-21, RUST-15) — tier: senior;
  files: `crates/spec/src/`, `crates/macros-core/src/spec/`, `crates/macros-core/src/client/method.rs`,
  `crates/core/src/catalog.rs`, `crates/test-macros/src/spec.rs`, tests beside them;
  done when: the T1 criteria hold in tests (`an_operation_without_a_client_has_no_client_method`,
  `a_marker_named_like_a_prelude_item_does_not_shadow_it`, a UI case for `default_codec` as an
  unknown argument, `a_marker_is_copy_and_debug`, `an_operation_names_its_spec`) and the checks pass
- [x] **T2 — The client surface** (GENERAL-18, RUST-15, RUST-16) — tier: senior; depends on: T1;
  files: `crates/macros-core/src/client/`, `crates/macros-core/src/spec/{client,accessors,expand,operation}.rs`,
  `crates/spec/src/{callable,client}.rs`, `crates/test-macros/`, `crates/test-utils/src/protocol/spec/`;
  done when: the T2 criteria hold in tests (`an_extra_method_is_callable_on_an_accessor_client`,
  `an_operation_named_transport_is_a_client_method`, `a_client_is_cloned_with_its_holder`,
  `a_deprecated_operation_warns_at_the_client_call` as a UI case, one called test per streaming
  shape, `a_client_call_is_send_for_both_holders`, a UI case for a shape and capability that
  disagree) and the checks pass
- [x] **T3 — The catalog's kind and contributor** (GENERAL-11, RUST-15) — tier: standard; depends on: T2;
  files: `crates/core/src/{catalog,descriptor}.rs`, `crates/di/src/descriptors/catalog/`,
  `crates/macros-core/src/{catalog.rs,hook/generate.rs,methods/init.rs,component.rs,inject/registrations.rs}`,
  `tests/descriptor_catalog.rs`, `tests/fixtures/`;
  done when: `the_entries_of_one_block_have_their_own_contributors` and
  `a_kind_is_named_by_its_descriptor_type` pass, no `kind =` remains in the repository, and the
  checks pass on both registry backends
- [x] **T4 — Impl-side checks and the remaining compiled cases** (GENERAL-2, GENERAL-18) — tier: senior;
  depends on: T3; files: `crates/macros-core/src/methods/spec_impl/`, `crates/macros-core/src/spec/bridge.rs`,
  `crates/di/src/descriptors/catalog/`, `crates/test-macros/`, `crates/test-utils/src/protocol/spec/`, `tests/ui/`;
  done when: the three UI cases (`not_a_spec`, `other_protocol`, `server_feature_off`) pin their
  messages with `tooling` on and off, `a_missing_base_implementation_is_listed` passes, the
  visibility specs compile, and the checks pass
- [ ] **Review** — `workflow:review` passes on the whole change

## Deviations

- **T2, a dependency is added (owner, Q57, 2026-12-24).** The Rules check says no dependency is
  added. T2 needs `TestTransport` to implement the streaming capabilities, whose associated types
  are bounded by `futures::Stream`, and `upwell-test-utils` could not name that trait. The owner
  approved `futures = { workspace = true, optional = true }` in `crates/test-utils/Cargo.toml`,
  enabled by its `app` feature. The crate is not published and `futures` already reaches it
  through `upwell-client`, so no package is new. `crates/test-utils/Cargo.toml` and `Cargo.lock`
  join the files to touch.
- **T2, `trailing_args` on streaming client methods (lead).** `ClientMethod::build` put
  `trailing_args` into the signature only for the unary capability and dropped them for the three
  streaming ones, though the field's docs state no such limit. T2 fixes it with a test, since an
  extra client method such as a `_with_headers` sibling of a streaming operation needs it.
- **T1, additions to the test protocol (implementer).** It gained a `service = ".."` key and a
  `#[server_only]` attribute to prove the protocol-key and no-client paths, and
  `ClientMethod::new` with its setters went into a new `client/builder.rs`.
- **T2, `CallableWith` is sealed: an accepted exception to RUST-16 (lead).** The plan specifies the
  seal, so a marker written by hand can no longer implement `CallableWith`; `#[spec]` is the only
  way to state which transports an operation is callable with. `SpecClient` can still be
  implemented by hand and `spec_client_impl` renders extra client methods directly.
- **T2, decisions of the implementer.** `#[allow(deprecated)]` goes on every generated client item,
  the protocol's extra ones included, so a protocol's own use of deprecated items there is silent
  too. The test protocol produces the shape mismatch with `#[shape(X, client = Y)]`, rejects
  `#[tagged]` and `client = ..` on a `#[server_only]` operation, and its macro source was split
  into `markers.rs` and `client.rs`.
- **T2, the default client call is public (lead, from the review).** A protocol's extra client
  method that reuses the default call had to copy the call name per capability and the parameter
  names. `upwell-macros-core` exposes them once, used by `ClientMethod::build` and by protocols.
- **T3, decisions of the implementer.** An entry's contributor carries a `DescriptorSource`, since
  core has no `SourceLocation`; `CatalogEntry::contributor` is an `Option<Contributor>` because
  `CatalogEntry::new` takes none. `Registration` and `CatalogEntry` got the kinds `registration`
  and `catalog_entry`. A third party names a kind as `crate/name`, like namespaced ids.
- **T3, `upwell-app/tooling` forwards `upwell-di/tooling` (lead).** The plan asked only for the
  facade edge, which left `GENERATED` false for a build that enables `upwell-app/tooling` alone
  while it has generated entries. A macro crate's `tooling` enabled alone remains such a case and
  is stated in the docs of `GENERATED`.
- **T3, review fix: a generated entry asserts `GENERATED` (lead).** `catalog_entry` emits a constant
  assertion on `catalog::GENERATED` beside each entry, so a macro crate's `tooling` without the
  facade's or `upwell-app`'s is a build error and no longer a wrong answer. `upwell-test-macros`
  forwards its `tooling` to `upwell/tooling` for that reason (approved by the lead, left to it by
  the owner).
- **T4, decisions of the implementer.** `server_feature_off` has its own test binary
  (`tests/ui_server_off.rs`), run by the `--no-default-features` step, with spec and impl in one
  crate, since a dev-dependency on `spec-crate` would be the owner's decision. The protocol
  message is built in a const function, `upwell_spec::__private::assert_protocol`. The generated
  checks sit at the trait name but keep the macro's span, or clippy reports generated code in the
  user's file. `SERVER` is a reserved registration name. The test protocol gained a
  `protocol = ".."` key. `SpecImplProtocol::new` takes the protocol name first.
- **Tidying pass (lead).** Commit `6a291e9b` on the top branch fixes what the gates of T2 and T3
  deferred. Moving `ComponentDescriptor` out of `component/mod.rs` (RUST-2) is left for #553.
