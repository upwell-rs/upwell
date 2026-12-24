//! The protocol author's seam for a trait impl: what a protocol hands the expansion of
//! `#[handlers] impl Spec for T`.

use proc_macro2::TokenStream;
use syn::{ItemImpl, PatType, Type};

use crate::extend::NoExt;
use crate::paths::Paths;

/// A protocol's part in `#[handlers] impl Spec for T`.
///
/// The expansion of a trait impl asks only this trait. It does not run the
/// [`ParseItem`](crate::ParseItem) and [`ParseMethod`](crate::ParseMethod) phases, and it emits
/// none of the extension's [`ToTokens`](quote::ToTokens) output, since those belong to an inherent
/// block. The macro's arguments are already parsed into the extension.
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
    /// Asked for every parameter of every method but the receiver, in order. Context parameters
    /// are not supported yet, so for now `Some(..)` is an error at the parameter.
    fn context_param(&mut self, arg: &PatType, paths: &Paths) -> syn::Result<Option<ContextParam>> {
        let _ = (arg, paths);

        Ok(None)
    }
}

/// The two ways to resolve the value of a context parameter. It is written as a literal, so each
/// stream is named where it is given.
pub struct ContextResolution {
    /// Resolves the value from the call context, the variable `cx`.
    pub from_call: TokenStream,
    /// Resolves the value from the ambient invocation, as a `Result`.
    pub from_ambient: TokenStream,
}

/// A protocol's description of a parameter that the call provides. Build it with
/// [`ContextParam::new`].
#[non_exhaustive]
pub struct ContextParam {
    /// The parameter, without the protocol's marker attributes.
    pub arg: PatType,
    /// Resolves the value from the call context, the variable `cx`.
    pub from_call: TokenStream,
    /// Resolves the value from the ambient invocation, as a `Result`.
    pub from_ambient: TokenStream,
    /// The items that assert at compile time that the value can be provided.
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
    #[must_use]
    pub fn with_assertion(mut self, assertion: TokenStream) -> Self {
        self.assertion = assertion;
        self
    }
}

/// The protocol-wide facts a [`ParseSpecImpl`] supplies for a trait impl. Build it with
/// [`SpecImplProtocol::new`].
#[non_exhaustive]
pub struct SpecImplProtocol {
    /// The type of the context an operation is called with on the server, as in
    /// [`SpecProtocol::call_context`](crate::spec::SpecProtocol::call_context).
    pub call_context: Type,
    /// The items that register the implementation with the protocol.
    pub register: TokenStream,
}

impl SpecImplProtocol {
    /// Describes a protocol whose operations are called on the server with a `call_context`. A
    /// protocol crate calls this from [`ParseSpecImpl::spec_impl`].
    ///
    /// `register` is the items that register the implementation, such as a `linkme` element. They
    /// stand in a `const _` block of their own, so their names clash with nothing. They read the
    /// operations from `<T as Spec>::__UPWELL_<REGISTRATION>`, whose name
    /// [`registration_const_ident`](crate::spec::registration_const_ident) gives. It holds the
    /// spec's provided operations too, whether or not the block overrides them.
    #[must_use]
    pub fn new(call_context: Type, register: TokenStream) -> Self {
        Self {
            call_context,
            register,
        }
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
