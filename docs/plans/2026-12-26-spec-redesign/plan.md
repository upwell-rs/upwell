# Spec redesign: plain traits, marked operations, generic specs

**Branch:** refactor/spec/redesign/op-markers
**Issue:** #219

## Goal

A spec is an ordinary Rust trait. A method is an API operation only when it carries an attribute
of the spec's protocol; every other method is left exactly as written, whatever its form. A spec
trait may be generic, so one trait describes a shared API shape (`Crud<T>`), and each concrete
`impl` of it is one API with its own identity. The rules that remain are the ones the wire forces,
and each is stated with its reason.

Today the test protocol claims every `async fn`, a generic spec trait is rejected, and a spec's
identity is fixed where the trait is written. The owner asked for this redesign before the 1.0
freeze and before the `upwell-rpc` and `upwell-http` seam issues are filed.

Decided by the owner (Needs you, 2026-12-26):

- The protocol's own attribute is the operation marker (`#[get("/x")]`, a bare `#[rpc]`). There is
  no core `#[op]`.
- The generic trait is the spec. There is no separate shape declaration plus concrete spec. The
  impl of a generic spec is concrete, and identity is given at each use.
- The impl's macro generates the client alias, with the identity filled in, for generic and
  non-generic specs alike, so clients are found in the same place.
- The id is the base address that the impl site sets and the protocol reads: for HTTP it is the
  base path. What lies below it, the address of each operation, is the spec's to decide.

## Acceptance criteria

- A protocol declares the attribute names that mark an operation. The core offers a trait method
  to the protocol only when it carries one of them, so no protocol can claim an unmarked method.
- In a spec trait, a method without a marker compiles unchanged in each of these forms: sync,
  `async fn` (not lowered), with type parameters, with `impl Trait` arguments, with `Self` in its
  types, with `&mut self` or no receiver, with a default body. The `#[handlers] impl` block
  implements such methods as plain Rust and they get no bridge, route, marker or client method.
- The test protocol's marker is a bare `#[op]`; its other attributes (`#[shape]`, `#[audited]`,
  `#[tagged]`, `#[server_only]`) mark an operation too, since each only makes sense on one.
- `#[test_spec] trait Crud<T> { #[op] async fn create(&self, item: T) -> Id; }` compiles, with
  bounds and a `where` clause on the trait, and with const parameters. It yields markers
  `crud::Create<T>` that implement `Operation` with `Input = (T,)`, and a client
  `CrudClient<T, C, H = C>`.
- `#[test_handlers] impl Crud<User> for Users` and `impl Crud<Order> for Orders` both register,
  and one test server serves both and a client of each reaches the right implementation.
- `#[test_handlers(id = "users", client = pub UsersClient)] impl Crud<User> for Users` gives that
  implementation the id `users` and generates `pub type UsersClient<C, H = C>`, a client of
  `Crud<User>` that calls under `users`. `UsersClient::new(transport)` needs no id. The alias
  exists in a build with the `client` feature alone, where the impl block itself is compiled out.
- Without `id` the implementation has the id of the trait, and without `client` no alias is
  generated. A non-generic spec needs neither; with `client = ..` it gets its alias the same way.
- The core does not interpret the id. The test protocol addresses an operation as
  `<id>.<operation>`, and the rustdoc of the seam says that an HTTP protocol reads it as the base
  path under which the spec's own operation paths are mounted.
- A crate that cannot see the impl can still name the same client: the identity trait is public
  and implemented by hand in three lines, and a test does so.
- Two implementations with the same id and version in one server are reported at server start,
  with both types named, by the same catalog check that reports a missing extended spec.
- A spec may extend a generic spec with arguments, `trait AdminApi: Crud<User>` with
  `extends(Crud<User>)`, and its client's accessor returns `CrudClient<User, C, &C>`.
- A user type or trait parameter named `C` or `H` no longer clashes with the generated client's
  parameters (closes that item of #553).
- Every rule an operation still has is listed in the rustdoc of `expand` with its reason, and each
  has a compile-fail case: `&self`, `async fn`, no type parameters on the operation itself,
  `name: Type` parameters, types that are `'static` and do not use `Self`.
- `tests/fixtures/spec-crate` holds a generic spec used twice, built with `client` alone and with
  `server` alone.
- The wiki spec pages describe the new model, and one issue each is filed in `upwell-rpc` and
  `upwell-http` with the seam's contract and migration notes.

## Approach

**Markers (T1).** `SpecProtocol` gains the list of marker attribute names. `claim_method` in
`crates/macros-core/src/spec/expand.rs` skips a method that carries none and calls
`parse_spec_method` only for the others; `parse_spec_method` then returns `SpecOp`, not
`Option<SpecOp>`. A method that carries a marker and is not a valid operation is an error, as
today. The unmarked method is not visited at all: no lowering, no checks. The same holds on the
impl side: `classify` and `split` in `methods/spec_impl` already act only on methods with context
parameters, and a context parameter on a method that is no operation becomes an error that says
so. Every existing spec in tests, UI cases and fixtures gains `#[op]`.

**Generic specs (T2).** `reject_generics` goes. The trait's generics (type and const parameters,
bounds, `where` clause) are repeated on everything generated outside the trait:

- a marker is `pub struct Create<T>(PhantomData<fn() -> T>)` with hand-written `Clone`, `Copy`
  and `Debug` impls that put no bound on `T`;
- `impl<T: Bounds> Operation for crud::Create<T>`, the protocol's marker impls and `CallableWith`
  carry the same generics;
- the client is `CrudClient<T.., __C, __H = __C>`. The transport parameters are renamed from `C`
  and `H` to names a user cannot write by accident, which also removes the clash #553 lists;
- the descriptor `crud::SPEC` stays one value per trait: it describes the shape, not an instance;
- the hidden constant named like the trait stays non-generic, and `extends(Crud<User>)` reaches it
  by the path without its arguments; the accessor of the extending client keeps the arguments.

Lifetime parameters on a spec trait stay rejected: operation types are `'static`. An operation's
types may now name the trait's parameters; the rule against `Self` and against the operation's
own type parameters stays, because a client has no implementing type and the wire has no generics.
The `ParseSpecMethod` seam hands the protocol the trait's generics through `SpecContext`, with a
helper that splits them for an `impl`, so a protocol does not rebuild them.

**Identity at each use (T3).** An implementation is identified by the spec it implements and an
id. `id = ".."` (a string literal or a path to a `&'static str` constant) is a core argument of a
spec impl block. `SpecImplDescriptor` records it, and the protocol receives it in
`ParseSpecImpl::spec_impl` and at registration, so the route's address is formed where the
implementation is registered and not where the trait is written. Without `id` the spec's own id
applies. The catalog gains `duplicate_spec_impls()` beside `missing_extended_impls()`, and the
test protocol's server panics on either at start. The test protocol addresses an operation as
`<id>.<operation>`; its `service = ".."` argument goes, since `id` now says the same.

The client learns the id through a type. `upwell_spec::SpecInstance` is a public trait with
`const SPEC: &'static SpecDescriptor` and `const ID: &'static str`. Every generated client gains a
last parameter for it, `CrudClient<T.., __C, __H = __C, __I = <the spec's own identity>>`, whose
default is a type the spec generates with the spec's id, so `LedgerApiClient<C>` reads as before.
`client = <vis> Name` on the impl block generates a hidden identity type that implements
`SpecInstance` with the block's id, and `<vis> type Name<C, H = C> = CrudClient<User, C, H, ThatType>`.
Both are emitted beside the block and outside its server gate, under the spec crate's `client`
feature check, so a client-only build has them. A protocol's client method reads the id as
`<__I as SpecInstance>::ID` through a helper the seam gives it, and forms the address at the call.
The trait can be implemented by hand, which is the path for a client in a crate that cannot see
the impl.

**Out of scope.** Associated types of the spec trait in operation types (`Self::Item`): a client
has no implementing type to read them from, and a trait parameter now covers the use. Generic
`impl` blocks (`impl<T> Crud<T> for Store<T>`): a registration names one type. Both keep their
present errors, reworded to say what to write instead.

**Order and compatibility.** Three stacked pull requests on `release/1.0.0`, each within the
500–1000 code-line guideline (tests and UI cases excluded), each building and passing the gates
alone. Everything here is a breaking change for protocol macro crates; the migration notes go in
the pull request bodies and into the two protocol issues. `CHANGELOG.md` is not edited.

## Rules check

- GENERAL-21 — breaking changes to the seam and to generated names; the owner decided that every
  change before 1.0 may break. Migration notes in each pull request body.
- GENERAL-11 — no dependency or feature is added or removed.
- GENERAL-18 — every acceptance criterion has a test or a compile-fail case named in its task.
- GENERAL-16, CLAUDE.md code organization — `spec/ops.rs` (225 lines) and `spec/client.rs` grow;
  the generics handling goes in a new leaf `spec/generics.rs`, not into those files.
- GENERAL-14, GENERAL-15 — no comments in function bodies; every new type has a doc comment.
- RUST-2, RUST-3 — new modules are leaf files; tests in sibling `tests.rs`.
- RUST-15 — new public enums and structs are `#[non_exhaustive]`; the catalog functions are
  `#[must_use]`.
- RUST-10 — the server-start checks panic with a message that names the types; no `unwrap()`.
- CLAUDE.md — commit with `mise exec -- git`; `cargo fmt --all` and the CI clippy invocation
  before each commit; no retries in tests.

## Stacks

- **Stack 1**: base `release/1.0.0`
  1. `refactor/spec/redesign/op-markers`: T1
  2. `feat/spec/redesign/generic-specs`: T2
  3. `feat/spec/redesign/impl-identity`: T3, T4
- **No branch**: T5, T6

## Files to touch

- `crates/macros-core/src/spec/extend/protocol.rs`, `extend/context.rs`, `extend/op.rs`
- `crates/macros-core/src/spec/expand.rs`, `lower.rs`, `ops.rs`, `client.rs`, `accessors.rs`,
  `bridge.rs`, `descriptor.rs`, `supertraits.rs`, `names.rs`, new `generics.rs`
- `crates/macros-core/src/client/` (the client block and `spec_client_impl`)
- `crates/macros-core/src/methods/spec_impl/` (`extend.rs`, `expand.rs`, `register.rs`,
  `classify.rs`, `check.rs`), `crates/macros-core/src/methods/args.rs`
- `crates/spec/src/client.rs`, `crates/spec/src/descriptor.rs`, new `crates/spec/src/instance.rs`
- `crates/di/src/descriptors/spec_impl.rs`, `crates/di/src/descriptors/catalog/extended.rs`, new
  `catalog/duplicates.rs`, `src/lib.rs` re-exports
- `crates/test-macros/src/` (`spec.rs`, `markers.rs`, `client.rs`, `handlers.rs`)
- `crates/test-utils/src/protocol/spec/` (`dispatch.rs`, `transport.rs`, routes)
- tests: `crates/test-macros/tests/*.rs`, `tests/ui/spec/*`, `tests/ui/spec_impl/*`,
  `tests/fixtures/spec-crate/`, `tests/ui/spec_features/`

## Open questions

None

## Tasks

- [x] **T1 — Operations are the marked methods; every other method is left alone** — tier: senior
  (changes the seam's contract and every spec in the tests); files:
  `crates/macros-core/src/spec/extend/protocol.rs`, `spec/expand.rs`, `spec/lower.rs`,
  `methods/spec_impl/classify.rs`, `crates/test-macros/src/spec.rs`, `markers.rs`, all specs under
  `crates/test-macros/tests/`, `crates/test-utils/src/protocol/spec/`, `tests/fixtures/spec-crate/`,
  `tests/ui/spec_features/`; adds: `SpecProtocol::with_markers(self, &[&str]) -> Self` and
  `ParseSpecMethod::parse_spec_method(..) -> syn::Result<SpecOp>`; tests: new
  `crates/test-macros/tests/spec_free_methods.rs` with one spec that has an operation beside a sync
  method, an unlowered `async fn`, a generic method, a method with `Self` in its types, a
  `&mut self` method and an associated function, each implemented and called; UI cases
  `spec/marker_on_sync_fn` (error: an operation must be an `async fn`),
  `spec_impl/context_param_on_free_method`; token test that a protocol is never offered an
  unmarked method; done when: the CI clippy invocation is clean and
  `cargo +1.101 nextest run --workspace --all-features --locked --no-fail-fast` passes apart from
  the known `cargo-upwell` fish completions test, with
  `cargo +1.101 test -p upwell-test-macros --no-default-features` passing
- [x] **T2 — A spec trait may be generic** — tier: senior (generics threaded through five
  generated items and the seam); depends on: T1; files: `crates/macros-core/src/spec/expand.rs`,
  new `spec/generics.rs` and `spec/generics/tests.rs`, `spec/ops.rs`, `spec/client.rs`,
  `spec/accessors.rs`, `spec/bridge.rs`, `spec/supertraits.rs`, `spec/extend/context.rs`,
  `crates/macros-core/src/client/`, `methods/spec_impl/check.rs`, `register.rs`,
  `crates/test-macros/src/spec.rs`, `client.rs`; adds: `SpecContext::generics() -> &syn::Generics`
  and `SpecContext::marker_ty(&Ident) -> syn::Result<Type>` (the marker with the trait's
  arguments); tests: new `crates/test-macros/tests/spec_generic.rs` (`Crud<T>` implemented for two
  types with two arguments, served by one server under two ids once T3 lands and under two
  transports until then; a bounded parameter; a const parameter; `AdminApi: Crud<User>` with its
  accessor); a test that a user type named `C` is usable as an operation type; UI cases
  `spec/lifetime_parameter`, `spec/op_type_uses_self` (kept), `spec_impl/generic_block` (kept,
  reworded); done when: the same commands as T1 pass, and
  `cargo check --no-default-features --features client` and `--features server` pass in
  `tests/fixtures/spec-crate`
- [x] **T3 — An implementation has its own id** — tier: senior (moves where an address is formed,
  across the seam, the catalog and the test protocol); depends on: T2; files:
  `crates/macros-core/src/methods/args.rs`, `methods/spec_impl/extend.rs`, `expand.rs`,
  `register.rs`, `crates/di/src/descriptors/spec_impl.rs`, `catalog/extended.rs`, new
  `catalog/duplicates.rs` and `catalog/duplicates/tests.rs`, `src/lib.rs`,
  `crates/spec/src/client.rs`, new `crates/spec/src/instance.rs`,
  `crates/macros-core/src/spec/client.rs`, new `methods/spec_impl/alias.rs`,
  `crates/test-macros/src/`, `crates/test-utils/src/protocol/spec/`; adds:
  `upwell_spec::SpecInstance` (`const SPEC`, `const ID`), the identity parameter of every generated
  client with the spec's own identity as default, the `client = <vis> Name` argument of a spec impl
  block, `SpecContext::instance_id() -> TokenStream` for a protocol's client method,
  `SpecImplDescriptor::id: &'static str`, `catalog::duplicate_spec_impls() -> Vec<DuplicateSpecImpl>`
  (`#[must_use]`, the struct `#[non_exhaustive]`), the `id` argument of a spec impl block; tests:
  in `spec_generic.rs`, `Crud<User>` as `users` and `Crud<Order>` as `orders` on one server, each
  client built from its generated alias with `new(transport)` alone and reaching its
  implementation; the alias usable in a `--no-default-features --features client` build; a client
  through a hand-written `SpecInstance`; two impls of one non-generic spec under two ids; a server
  with two impls of one id panics at start naming both types; `missing_extended_impls` still
  reports with ids in play; UI cases `spec_impl/id_not_a_string`, `spec_impl/client_name_taken`; done when: the same commands as
  T2 pass, plus `cargo +1.101 test -p upwell-di --lib catalog` and
  `cargo +1.101 nextest run -p upwell-test-macros --features tooling`
- [x] **T4 — The fixture and the rustdoc show the model** — tier: standard; depends on: T3; files:
  `tests/fixtures/spec-crate/src/lib.rs`, `crates/macros-core/src/spec/expand.rs` (rustdoc of
  `expand`: the remaining rules of an operation, each with its reason), `crates/spec/src/lib.rs`
  crate docs, `crates/test-macros/src/lib.rs` macro docs; adds: a generic spec in the fixture used
  with two type arguments, each impl generating its client alias; done when:
  `cargo +1.101 test --doc --workspace --all-features --locked` passes and the fixture checks with
  `client` alone and with `server` alone
- [ ] **T5 — Rewrite the wiki spec pages** — tier: standard; depends on: T4; files: `Specs.md`,
  `Spec-Clients.md`, `Implementing-a-Spec.md`, `Guide-Writing-a-Protocol.md`,
  `Roadmap-and-Status.md` in the wiki checkout `/home/tosic-killer/dev/upwell-rs/upwell.wiki`;
  done when: every code sample on those pages matches a test or the fixture, and the lead has read
  the diff; the push waits for the owner's yes
- [ ] **T6 — File the protocol issues** — tier: standard; depends on: T4; done when: one issue in
  `upwell-rs/upwell-rpc` and one in `upwell-rs/upwell-http` are drafted through
  `issues:create-issue` with the seam's contract (markers, generics, the id of an implementation)
  and the migration notes of T1 to T3, and created after the owner approved each draft
- [ ] **Review** — `workflow:review` passes on the whole change

## Deviations

- **The key that addresses an implementation belongs to the protocol (owner, 2026-12-26, after
  approval).** "rpc services have id, http has path, we dont restrict the naming." T3 therefore
  adds no core `id` argument to a spec impl block. A protocol parses its own key (`id = ".."` for
  an RPC protocol, `path = ".."` for an HTTP one) and hands the value to the core through
  `SpecImplProtocol` as the implementation's address. The core records it in
  `SpecImplDescriptor` and in the generated identity type (`SpecInstance`), under the neutral name
  `address`, and never interprets it. `client = <vis> Name` stays a core argument. The test
  protocol keeps the key name `id`. Wherever the Approach, the acceptance criteria and T3 say "the
  core argument `id`", read "the protocol's key"; `SpecImplDescriptor::id` becomes
  `SpecImplDescriptor::address`, `SpecInstance::ID` becomes `SpecInstance::ADDRESS`, and the UI
  case `spec_impl/id_not_a_string` is the test protocol's. The macros stay as they are (owner, Q63): a
  protocol names its own impl macro (`handlers`, or `service` for RPC), and the core's handlers
  entry point keeps treating a trait impl block as a spec impl, as it does today.
- **T1, decided by the implementer.** A context parameter on a method that is no operation is
  reported by a constant assertion against the spec's descriptor
  (`upwell_spec::__private::assert_operation`, emitted from `methods/spec_impl/check.rs`), because
  the impl macro cannot see the trait; the compiler's own error about the missing call bridge
  stays beside it. A marker is matched by its bare name: `#[http::get]` and a marker inside
  `cfg_attr` do not mark a method. `SpecProtocol::new` starts with no markers, so a protocol that
  does not call `with_markers` gets specs without operations. `NoExt::parse_spec_method` returns
  the "needs a protocol" error. `#[op]` may stand beside another marker of the test protocol. The
  constant-message helper moved to `crates/spec/src/__private/message.rs`.
- **T2, decided by the implementer.** Every type parameter of a spec trait gains `Send + 'static`
  (asked of the owner as Q64). Bounds and predicates that name `Self`, and attributes on
  parameters, stay on the trait only. A default on a trait parameter and a `cfg` on one are
  rejected, as lifetimes are. Marker and client types put no bound on the parameters; markers
  implement `Default`. The client's transport parameter is `__UpwellTransport` in both client
  forms (`client::transport_param()`). `SpecContext::marker_path` is replaced by `marker_ty`, and
  `generics()`, `with_generics()` and `trait_path()` are added; `spec_client_impl` takes the
  generics as a third argument. An accessor keeps type and const arguments and drops
  associated-type constraints. The type of a const parameter must be a primitive name. Seen for
  T3: one type that implements `Crud<User>` and `Crud<Order>` meets the same address until
  implementations have their own, and `missing_extended_impls` compares the per-trait descriptor,
  so it cannot tell the two apart.
- **T2, decided by the owner (Q64).** The macro adds no bound to the trait's type parameters: the
  user writes `Send + 'static` where an operation needs them. A parameter that lacks one gets a
  compile error of ours that names the parameter, the operation and the bound to add, not only
  the compiler's own "future is not `Send`". This replaces the first sentence of the entry above.
  How it is built: `spec/carried.rs` emits one hidden check per type that an operation carries,
  with a `#[diagnostic::on_unimplemented]` message that names the type, the operation and the
  spec; the type system decides, so a bound through another trait or a `where` clause counts and
  a parameter no operation carries needs none. A missing `'static` alone is reported in rustc's
  own words (E0310, with the right suggestion), since rustc offers no hook for that message. The
  generated `Operation` and `CallableWith` impls carry `where <marker>: 'static`, so
  `Operation: 'static` stays; a protocol trait with `Operation` as its supertrait writes the same
  predicate on its marker impls. A `where` predicate that names `Self` in one bound keeps its
  other bounds beside the trait.
- **T3, split and decided by the implementer.** This branch holds the address half of T3 (1,105
  code lines); the `client = <vis> Name` argument and its generated alias follow as a fourth
  stacked pull request, on a branch started from this one, so T3 is ticked there. Each spec
  generates the struct `<Trait>ClientAt<.., I, C, H = C>` with the instance `I`, and
  `<Trait>Client<.., C, H = C>` is its alias at the spec's own id: a last defaulted instance
  parameter did not infer for a bare `Client::new(t)` (E0282). The `SpecInstance` bound sits on
  `new`. A protocol gives the address with `SpecImplProtocol::with_address(expr)`; client methods
  read `SpecContext::instance_address()`. `catalog::duplicate_spec_impls()` lists pairs with the
  same protocol, spec id, version and address; the test server checks the types it serves when
  it starts. Two different specs at one address are not duplicates. The test protocol's key is
  `id`, a string literal or the path of a constant, and its paths are `<address>.<operation>`.
  `missing_extended_impls` still cannot tell `Crud<User>` from `Crud<Order>`: the extending impl
  knows only the per-trait descriptor. An accessor (`admin.crud()`) calls the extended spec at
  its own id; an implementation at another address is reached with `over(admin.transport())`.
  The first commit of the branch fixes row F12 of the gate below it.

### T3 and T4, second half: the client alias (branch `feat/spec/redesign/client-alias`)

The alias was built on a fourth branch on top of `feat/spec/redesign/impl-identity`, together with
T4, to keep the address pull request from growing further. Decisions of the implementer:

- An impl block with `client = ..` is compiled only with its crate's `server` feature, and its alias
  only with `client`. The crate must declare both features, checked the way a spec trait's are. The
  macro adds the gate itself: rustc evaluates a `#[cfg]` written on the block before the macro runs,
  so a gate written by the user would remove the client too. A block without `client` is unchanged.
- The instance is a hidden type with the alias's visibility. The user's address expression is
  emitted once, in the instance's `SpecInstance` impl, and the registration reads it from there.
- `<Trait>ClientAt` is found beside the trait's path as written in the impl header, so a block that
  imports the trait imports `<Trait>ClientAt` too.
- `Self` in a trait argument together with `client` is an error, as in `extends(..)`.
- `client` is a core key, matched before the protocol's keys: no protocol can use it as its own.
