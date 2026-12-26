//! The expansion of a spec trait.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{ItemTrait, TraitItem, TraitItemFn, parse_quote};

use crate::attr::attrs_named;
use crate::extend::ParseKeyed;
use crate::paths::Paths;

use super::descriptor::SpecIdentity;
use super::features::SpecFeature;
use super::operation::ClaimedOp;
use super::ops::ModuleNames;
use super::{ParseSpecMethod, SpecArgs, SpecContext};
use super::{bridge, carried, client, features, generics, lower, names, ops, supertraits};

#[cfg(test)]
mod tests;

/// Lowers the spec trait `item` for the protocol `Ext`.
///
/// A method that carries one of the protocol's
/// [marker attributes](super::SpecProtocol::with_markers) is an operation. It becomes a method that
/// returns a `Send` future, and the trait gains the hidden items an implementation is registered
/// through: its descriptor, its registration constant and one call bridge per operation. Every
/// other method is emitted as it was written, whatever its form: it may be sync, an `async fn`, a
/// generic method or an associated function, and it has no marker type, bridge, route or client
/// method.
///
/// The rules of an operation come from the wire, and each breach is an error at the method:
///
/// - It is an `async fn` and not `unsafe` or `extern`: a call crosses a connection, which only a
///   future can wait for, and a client has no contract but the types to uphold.
/// - It takes `&self`: calls run at the same time and share one implementation.
/// - It has no type or const parameters, `impl Trait` included, and no `where` clause: a call
///   carries values and no types, so both sides must know the types beforehand. A parameter of the
///   trait is fixed by each implementation and may be used instead.
/// - Its parameters are written `name: Type`, since the generated items name them.
/// - Its types borrow nothing and are `Send + 'static`: they are decoded from a message on another
///   machine and move between threads there.
/// - Its types do not use `Self`: a client has no implementing type.
/// - Neither it nor a parameter has `cfg_attr`, and no parameter has `cfg`, since the generated items
///   have to repeat the condition.
///
/// Beside the trait come the module named by `ops = ..`, or by the trait's name in snake case,
/// with a marker type per operation that implements `Operation` and the spec's descriptor
/// `SPEC`, and a hidden constant with the trait's name through which `extends(..)` of another
/// spec reaches that descriptor.
///
/// The client `<Trait>Client<C>` comes beside the trait too, with a method per operation that
/// the protocol gave a client method and a `CallableWith` impl for its marker. `C` is the
/// transport. A second parameter, which defaults to `C`, is what the client holds it through. Both
/// have generated names, so a type of the user may be named `C`. The client implements
/// `SpecClient`, whose `over` builds one over a shared or borrowed transport, and is `Clone` when
/// what it holds is. A `#[deprecated]` attribute of an operation is repeated on its client method,
/// and one of the trait on the client type.
///
/// `<Trait>Client` is an alias of `<Trait>ClientAt<I, C>` for the implementation at the spec's own
/// address, its id. `I` is the `SpecInstance` that says which implementation is called, so an
/// implementation with an address of its own has a client through an instance that names it.
/// `client = <vis> Name` at the `impl` block generates both the instance and an alias for it; see
/// [`ParseSpecImpl`](crate::methods::ParseSpecImpl). A crate that cannot see the block writes them by
/// hand and imports `<Trait>ClientAt`, which is beside the trait.
///
/// For every spec `path::HealthApi` of `extends(..)`, the client has a method named by the last
/// segment of the path in snake case, `health_api()`, that gives `path::HealthApiClient` over the
/// same transport, borrowed. It calls the extended spec at that spec's own address. A client of an
/// extended implementation with another address is built with `over(client.transport())` on its own
/// type. The client type is found by its name beside the written path, so a
/// spec that is imported under another name needs its client imported under the matching one:
/// `use path::{HealthApi as Probe, HealthApiClient as ProbeClient};` for `extends(Probe)`. The
/// client type exists only with the `client` feature, so a crate that is also built without it
/// imports the client on its own, under the same gate:
///
/// ```ignore
/// use path::HealthApi as Probe;
/// #[cfg(feature = "client")]
/// use path::HealthApiClient as ProbeClient;
/// ```
///
/// A client that an accessor gave hands on its borrow of the transport, so the client its own
/// accessor returns does not borrow it. Only a client that holds its transport as `C` or as `&C`
/// has accessors.
///
/// The trait may have type and const parameters, with bounds and a `where` clause, which the types
/// of its operations may name. Everything beside the trait `Crud<T>` repeats them: the marker
/// `crud::Create<T>`, its impls and the client `CrudClient<T, C>`. The descriptor `crud::SPEC` is
/// one for all, since it describes the shape of the API. `extends(Crud<User>)` names the extended
/// spec with its arguments, and the accessor `crud()` gives `CrudClient<User, C, &C>`. The
/// implementations of `Crud<User>` and `Crud<Order>` have the same id, so on one server they need an
/// address each.
///
/// The macro adds no bound to a parameter. What an operation carries must be `Send + 'static` to
/// travel, so the trait says so where a type of an operation depends on it: `Crud<T: Send +
/// 'static>`, or a bound that implies it, such as `T: Message` where `trait Message: Send + 'static`.
/// A forgotten bound is an error at the parameter that names the operation and what to write. A
/// parameter that no operation uses needs none.
///
/// A bound that names `Self` holds for the trait alone. The type of a const parameter is written by
/// its primitive name, such as `usize`, since the module of the markers names it too and an alias
/// is not in scope there.
///
/// The client items are compiled only with the `client` feature of the crate that writes the
/// spec, and the registration constant and the call bridges only with its `server` feature. The
/// features of the macro crate have no part in it. A spec that extends one of another crate needs
/// that crate's halves too, so its own crate forwards both features in `Cargo.toml`:
///
/// ```toml
/// [features]
/// server = ["health/server"]
/// client = ["health/client"]
/// ```
///
/// A crate that does not declare both features gets an error that names the missing one. That
/// check is Cargo's `unexpected_cfgs` lint, not a rule of the language. It is silent, and the half
/// is missing without a word, when the compiler is not told the declared features (a build
/// without Cargo that passes no `--check-cfg`), when the crate is built as a dependency from a
/// registry or a git repository (Cargo caps the lints of those), and when the crate's own
/// `check-cfg` configuration expects the feature.
///
/// The module of the markers shares its namespace with crates: beside a trait `LedgerApi`, the
/// module `ledger_api` hides a crate `ledger_api`. Reach the crate as `::ledger_api`, or give the
/// module another name with `ops = ..`.
///
/// The request, response and error types of an operation become the associated types of its
/// marker's `Operation` impl, so they must be at least as visible as the trait, borrow nothing
/// and not use `Self`.
///
/// # Errors
///
/// When the protocol rejects the trait or a method, when a marked method is not a valid
/// operation, when the trait has a lifetime parameter or a parameter with a default or a condition,
/// when `extends(..)` names a path that is not a supertrait, when the protocol's registration
/// constant would take the descriptor's name, when an operation or the trait gives no name for a
/// marker or for the module or a name that is taken, when two operations give the same marker
/// name, when an operation takes the name of the client's constructor or of an extended spec's
/// accessor, when an operation's client method calls another shape than the operation has, when an
/// extended spec gives no name for its accessor or a name that is taken, or when a type the
/// protocol hands in borrows. Tokens of the protocol that do not parse are an error as well.
pub fn expand<Ext>(
    mut args: SpecArgs<Ext>,
    mut item: ItemTrait,
    paths: &Paths,
) -> syn::Result<TokenStream>
where
    Ext: ParseKeyed + ParseSpecMethod,
{
    let protocol = args.ext.spec_context(&item, paths)?;
    let identity = SpecIdentity::from_args(&mut args, &item);
    let module = names::module_ident(args.ops.take(), &item.ident)?;
    let generics = generics::declare(&item.generics)?;
    let cx = SpecContext::new(item.ident.clone(), paths.clone(), protocol, module)
        .with_docs(attrs_named(&item.attrs, "doc"))
        .with_generics(generics);
    let module = &cx.module;
    let descriptor = parse_quote!(&#module::SPEC);

    bridge::reject_reserved_registration(&cx.protocol)?;
    supertraits::check_extends(&identity.extends, &item)?;

    let claimed = claim_methods(&mut args.ext, &mut item, &cx)?;
    let names = ModuleNames::new(&item, &claimed, &cx)?;
    let feature_check = features::declaration_check(
        &item.ident,
        &[SpecFeature::Server, SpecFeature::Client],
        &names.spec_cfgs,
    );
    let checks = carried::checks(&claimed, &names.spec_cfgs, &cx);
    let module_items = ops::items(&item, &names, &identity, &claimed, &cx)?;
    let client_items = client::items(&item, &names, &identity.extends, &claimed, &args.ext, &cx)?;

    supertraits::add_required(&mut item);
    bridge::add_items(&mut item, descriptor, claimed, &cx)?;

    Ok(quote!(#checks #item #feature_check #module_items #client_items))
}

/// Offers every marked method to the protocol once, and checks and lowers it. A method without a
/// marker is not visited. The errors of all operations are reported together.
fn claim_methods<Ext: ParseSpecMethod>(
    ext: &mut Ext,
    item: &mut ItemTrait,
    cx: &SpecContext,
) -> syn::Result<Vec<ClaimedOp>> {
    let mut ops = Vec::new();
    let mut errors: Option<syn::Error> = None;

    for trait_item in &mut item.items {
        let TraitItem::Fn(method) = trait_item else {
            continue;
        };

        if !cx.protocol.marks(method) {
            continue;
        }

        match claim_method(ext, method, cx) {
            Ok(op) => ops.push(op),

            Err(error) => match &mut errors {
                Some(errors) => errors.combine(error),

                None => errors = Some(error),
            },
        }
    }

    errors.map_or(Ok(ops), Err)
}

/// Asks the protocol for its description of the operation `method`, and checks and lowers it.
fn claim_method<Ext: ParseSpecMethod>(
    ext: &mut Ext,
    method: &mut TraitItemFn,
    cx: &SpecContext,
) -> syn::Result<ClaimedOp> {
    let op = ext.parse_spec_method(method, cx)?;
    let lowered = lower::lower_method(method)?;

    op.check_client_shape(&method.sig.ident)?;

    Ok(ClaimedOp::new(method, lowered, op))
}
