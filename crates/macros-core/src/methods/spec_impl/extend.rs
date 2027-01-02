//! The protocol author's seam for a trait impl: what a protocol hands the expansion of
//! `#[handlers] impl Spec for T`.

use proc_macro2::{Span, TokenStream};
use syn::{Expr, Ident, ItemImpl, LitStr, PatType, Type};

use crate::extend::NoExt;
use crate::paths::Paths;

/// A protocol's part in `#[handlers] impl Spec for T`.
///
/// The expansion of a trait impl asks only this trait. It does not run the
/// [`ParseItem`](crate::ParseItem) and [`ParseMethod`](crate::ParseMethod) phases, and it emits
/// none of the extension's [`ToTokens`](quote::ToTokens) output, since those belong to an inherent
/// block. The macro's arguments are already parsed into the extension.
///
/// Before the protocol's registration the expansion checks the trait. Each of these mistakes is an
/// error at the trait's name in the `impl` header, whatever features the build has on:
///
/// - The trait is no spec, because its `#[spec]` attribute is missing or the path names another
///   trait. The compiler then finds no associated constant `__UPWELL_SPEC` in the trait.
/// - The spec is written for another protocol than [`SpecImplProtocol::name`]. The error names both.
/// - The crate that defines the spec has its `server` feature off. The error says to turn it on.
///
/// The compiler may report on top what the protocol's own items do not find in the trait.
///
/// An impl of an extending spec does not register the specs it extends: each needs a block with the
/// macro. One without it compiles, and its operations are missing at run time. A protocol's server
/// calls `upwell::catalog::missing_extended_impls` when it starts, which lists such blocks in a
/// build with the `tooling` feature. It calls `upwell::catalog::duplicate_spec_impls` too, which
/// lists the implementations of one spec that have the same address.
///
/// An implementation has an address, under which its operations are called. The protocol has a key of
/// its own for it, which it parses and hands to [`SpecImplProtocol::with_address`]. Its server forms
/// the address of an operation from the constant [`address_const_ident`] where the implementation is
/// registered, and its clients from
/// [`SpecContext::instance_address`](crate::spec::SpecContext::instance_address).
///
/// The framework generates the client of an implementation, and a protocol does nothing for it. The
/// argument `client = <vis> Name` works in the macro of every protocol:
///
/// ```ignore
/// #[handlers(id = "users", client = pub UsersClient)]
/// impl specs::Crud<User> for Users { .. }
///
/// let users = UsersClient::new(transport);
/// ```
///
/// - `UsersClient<C, H = C>` is an alias of `specs::CrudClientAt<User, I, C, H>`, where `I` is a
///   hidden `SpecInstance` with the address of the block. The registration reads the address from
///   the same type. A spec without parameters is no different.
/// - The client type and the hidden constant with the trait's name are found beside the path of the
///   trait in the `impl` header, so a block that names the trait by an import imports its
///   `<Trait>ClientAt` too, under the `client` feature.
/// - The crate of the block declares the features `server` and `client`, as a crate that writes a
///   spec does, and forwards them to the crate of the spec. The block and its registration are then
///   compiled only with `server`, and the alias only with `client`, so a build of the client half
///   has the alias without the type that implements the spec. What the address and the arguments of
///   the trait name must exist in both.
/// - The block needs no `#[cfg]` of its own. The compiler evaluates one before the macro runs, so it
///   takes the client away together with the block.
///
/// Without `client` there is no alias, and the block depends on no feature of its crate.
pub trait ParseSpecImpl: Default {
    /// Describes the protocol for the trait impl `item`, whose spec is a trait of that protocol.
    /// Asked before any parameter.
    ///
    /// A method with a marker of an inherent block, such as `#[init]` or `#[hook]`, is an error of
    /// its own and is not in `item`. An extension that does not support specs returns an error
    /// here.
    fn spec_impl(&mut self, item: &ItemImpl, paths: &Paths) -> syn::Result<SpecImplProtocol>;

    /// Says whether the parameter `arg` is a context parameter: one the spec does not have, whose
    /// value comes from the call and not from the caller. `None`, the default, is a parameter of
    /// the spec.
    ///
    /// Asked for every parameter of every method but the receiver, in order. An error is reported,
    /// and the parameter then counts as a context parameter. A block does not show which methods
    /// are operations, so the protocol is asked about the others too. Only an operation has a call
    /// to resolve a value from: a context parameter of another method is an error that names the
    /// method. A method without context parameters is emitted as it was written.
    ///
    /// A method with context parameters must be an `async fn` over `&self` without `cfg_attr`, with
    /// the context parameters after those of the spec. It becomes three:
    ///
    /// - the trait method, with the signature of the spec. It resolves the values with
    ///   [`from_ambient`](ContextResolution::from_ambient), for a caller that has no call context,
    ///   and panics if one does not resolve, naming the method and its context parameters;
    /// - an override of the hidden bridge [`bridge_ident`](crate::spec::bridge_ident) names, which
    ///   the protocol's route calls. It resolves the values with
    ///   [`from_call`](ContextResolution::from_call) and replaces the protocol's
    ///   [dispatch](crate::spec::SpecOp::with_dispatch) body;
    /// - the body, with every attribute but the docs, as the method `__upwell_impl_<op>` of a hidden
    ///   trait that extends the spec. An attribute that reads the method's name, such as
    ///   `#[instrument]`, sees that one. `Self` is the implementing type, which another crate may
    ///   define, and `Self::Type` is the associated type of the spec, as in any method of the
    ///   block.
    ///
    /// The block then stands in a `const _`, so two blocks never clash, whatever their specs and
    /// types are named.
    fn context_param(&mut self, arg: &PatType, paths: &Paths) -> syn::Result<Option<ContextParam>> {
        let _ = (arg, paths);

        Ok(None)
    }
}

/// The two ways to resolve the value of a context parameter. It is written as a literal, so each
/// stream is named where it is given.
///
/// Both are expressions in the body of an `async fn`, so they may `.await`, and both must give the
/// same value for the same call: a protocol runs its routes inside the invocation that
/// `from_ambient` reads. The value has the type of the parameter.
///
/// The futures they await become part of the operation's future, which must be `Send`. A protocol
/// function that is generic over the parameter's type therefore returns
/// `impl Future<Output = ..> + Send`: with an `async fn` the compiler looks inside the future and
/// rejects a trait object such as `Arc<dyn Trait>`, because it no longer knows it is `'static`.
pub struct ContextResolution {
    /// Resolves the value from the call context, the variable that
    /// [`call_context_ident`](crate::spec::call_context_ident) names, a `&mut` to
    /// [`SpecImplProtocol::call_context`]. It reads no ambient state.
    ///
    /// It yields the value and not a `Result`, since the bridge returns what the operation
    /// returns. When there is no value, the protocol ends the call through its own call context:
    /// it records the failure there and awaits a future that never completes, and the dispatcher,
    /// which races the route against that record, drops the route and answers with the failure.
    pub from_call: TokenStream,
    /// Resolves the value from the ambient invocation, as a `Result` whose error implements
    /// [`std::error::Error`].
    pub from_ambient: TokenStream,
}

/// A protocol's description of a parameter that the call provides. Build it with
/// [`ContextParam::new`].
#[non_exhaustive]
pub struct ContextParam {
    /// The parameter, without the protocol's marker attributes.
    pub arg: PatType,
    /// See [`ContextResolution::from_call`].
    pub from_call: TokenStream,
    /// See [`ContextResolution::from_ambient`].
    pub from_ambient: TokenStream,
    /// The items that assert at compile time that the value can be provided, in a `const _` block
    /// beside the impl block, where `Self` is not defined.
    pub assertion: TokenStream,
}

impl ContextParam {
    /// Describes the parameter `arg`, whose value `resolution` resolves. A protocol crate calls
    /// this from [`ParseSpecImpl::context_param`].
    ///
    /// There is no assertion.
    #[must_use]
    pub fn new(arg: PatType, resolution: ContextResolution) -> Self {
        let ContextResolution {
            from_call,
            from_ambient,
        } = resolution;

        Self {
            arg,
            from_call,
            from_ambient,
            assertion: TokenStream::new(),
        }
    }

    /// Sets the items that assert at compile time that the value can be provided.
    /// [`di::assert_parameters`](crate::di::assert_parameters) gives those for an injected type.
    #[must_use]
    pub fn with_assertion(mut self, assertion: TokenStream) -> Self {
        self.assertion = assertion;
        self
    }
}

/// The name of the constant that holds the implementation's address, a `&'static str`, with the
/// call-site span. A protocol names it so in the items of [`SpecImplProtocol::register`].
#[must_use]
pub fn address_const_ident() -> Ident {
    Ident::new("__UPWELL_ADDRESS", Span::call_site())
}

/// The protocol-wide facts a [`ParseSpecImpl`] supplies for a trait impl. Build it with
/// [`SpecImplProtocol::new`].
#[non_exhaustive]
pub struct SpecImplProtocol {
    /// The protocol's name, as in [`SpecProtocol::name`](crate::spec::SpecProtocol::name). A spec
    /// with another one cannot be implemented with this protocol's macro.
    pub name: LitStr,
    /// The type of the context an operation is called with on the server, as in
    /// [`SpecProtocol::call_context`](crate::spec::SpecProtocol::call_context).
    pub call_context: Type,
    /// The items that register the implementation with the protocol.
    pub register: TokenStream,
    /// The address of the implementation. See [`with_address`](Self::with_address).
    pub address: Option<Expr>,
}

impl SpecImplProtocol {
    /// Describes the protocol `name`, whose operations are called on the server with a
    /// `call_context`. A protocol crate calls this from [`ParseSpecImpl::spec_impl`].
    ///
    /// `register` is the items that register the implementation, such as a `linkme` element. They
    /// stand in a `const _` block of their own, so their names clash with nothing and shadow nothing
    /// that the address names. They read the
    /// operations from `<T as Spec>::__UPWELL_<REGISTRATION>`, whose name
    /// [`registration_const_ident`](crate::spec::registration_const_ident) gives. It holds the
    /// spec's provided operations too, whether or not the block overrides them. The address is in
    /// the constant that [`address_const_ident`] names.
    ///
    /// The address is the spec's id until [`with_address`](Self::with_address) sets another.
    #[must_use]
    pub fn new(name: LitStr, call_context: Type, register: TokenStream) -> Self {
        Self {
            name,
            call_context,
            register,
            address: None,
        }
    }

    /// Sets the address of the implementation, a constant expression of the type `&'static str` such
    /// as a literal or the path of a constant. A protocol calls it with the value of its own key,
    /// `id = ".."` or `path = ".."`.
    ///
    /// The framework records it for the catalog and for the clients of the implementation, and never
    /// reads it. For an RPC protocol it may be the name of a service, and for an HTTP protocol the
    /// base path under which the operation paths of the spec are mounted.
    #[must_use]
    pub fn with_address(mut self, address: Expr) -> Self {
        self.address = Some(address);
        self
    }
}

impl ParseSpecImpl for NoExt {
    fn spec_impl(&mut self, item: &ItemImpl, _paths: &Paths) -> syn::Result<SpecImplProtocol> {
        let spec = item.trait_.as_ref().map(|(_, spec, _)| spec);

        Err(syn::Error::new_spanned(
            spec,
            "`#[methods]` does not accept a trait impl",
        ))
    }
}
