//! Records that describe a handler block for the contract of its service.
//!
//! A protocol macro checks [`enabled`], describes each method of the block with
//! [`ContractRecord::method`], and adds the result to its output. `finish!` reads it from the
//! compiler's output, as [`upwell_contract`] explains. In the normal build of the crate the macro
//! adds nothing.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::visit_mut::{self, VisitMut};
use syn::{
    Attribute, BoundLifetimes, GenericParam, Ident, Lifetime, QSelf, TraitBound, Type, TypeBareFn,
    TypeImplTrait, TypePath,
};
use upwell_contract::{
    CONTRACT_ENV, Contract, ContractError, Marker, Operation, Protocol, record_function,
};

/// Whether the compiler runs for the contracts of the crate.
pub fn enabled() -> bool {
    std::env::var_os(CONTRACT_ENV).is_some()
}

/// The description of one handler block, for the protocol `P`.
pub struct ContractRecord<'a, P: Protocol> {
    self_ty: &'a Type,
    self_name: String,
    name: String,
    attributes: P::Service,
    functions: TokenStream,
}

impl<'a, P: Protocol> ContractRecord<'a, P> {
    /// Describes the block `impl self_ty` as the service `name`.
    ///
    /// Every block of one service has the same `attributes`.
    pub fn new(self_ty: &'a Type, name: &str, attributes: P::Service) -> Self {
        Self {
            self_ty,
            self_name: quote!(#self_ty).to_string(),
            name: name.to_owned(),
            attributes,
            functions: TokenStream::new(),
        }
    }

    /// Starts to describe the method `name` with the given attributes.
    ///
    /// Its `#[cfg]` attributes are copied to the generated functions, because the compiler has not
    /// applied them when an attribute macro sees the block. The operation is left out of the
    /// contract when the method is left out of the app.
    pub fn method(&mut self, name: &str, attributes: &[Attribute]) -> MethodRecord<'_, 'a, P> {
        let conditions = attributes
            .iter()
            .filter(|attribute| attribute.path().is_ident("cfg"));

        MethodRecord {
            name: name.to_owned(),
            conditions: quote!(#(#conditions)*),
            markers: TokenStream::new(),
            block: self,
        }
    }

    /// Generates the functions that carry the description. They belong beside the `impl` block.
    pub fn into_tokens(self) -> TokenStream {
        self.functions
    }
}

/// The description of one method.
pub struct MethodRecord<'r, 'a, P: Protocol> {
    block: &'r mut ContractRecord<'a, P>,
    name: String,
    conditions: TokenStream,
    markers: TokenStream,
}

impl<P: Protocol> MethodRecord<'_, '_, P> {
    /// Describes a type exactly as the method writes it.
    ///
    /// `place` tells the types of one method apart, such as `output`. Lifetimes of the method and
    /// its block become `'static`, because the type is named outside them.
    pub fn marker(&mut self, place: &str, ty: &Type) -> Marker {
        let marker = Marker::new([self.block.self_name.as_str(), self.name.as_str(), place]);
        let function = Ident::new(marker.as_str(), Span::call_site());
        let conditions = &self.conditions;
        let mut outside = OutsideMethod::new(self.block.self_ty);
        let mut ty = ty.clone();

        outside.visit_type_mut(&mut ty);

        let local = if outside.is_opaque {
            quote!(0)
        } else {
            quote!(crate::__upwell_contract::Paths::<#ty>::LOCAL)
        };

        self.markers.extend(quote! {
            #conditions
            #[doc(hidden)]
            fn #function(_: #ty) -> [(); #local] {
                loop {}
            }
        });

        marker
    }

    /// Adds the operation that the method handles. Its types are markers from
    /// [`marker`](Self::marker).
    pub fn operation(self, operation: Operation<P, Marker>) -> Result<(), ContractError> {
        let block = self.block;
        let name = record_function([block.self_name.as_str(), self.name.as_str()]);
        let function = Ident::new(&name, Span::call_site());
        let contract: Contract<P, Marker> = Contract::new(
            block.name.clone(),
            block.attributes.clone(),
            vec![operation],
        );
        let record = contract.to_json()?;
        let conditions = self.conditions;
        let markers = self.markers;

        block.functions.extend(quote! {
            #markers

            #conditions
            #[doc(hidden)]
            fn #function() -> &'static str {
                #record
            }
        });

        Ok(())
    }
}

/// Rewrites a type so that it can stand outside its `impl` block.
struct OutsideMethod<'a> {
    self_ty: &'a Type,
    /// Lifetimes that the type itself declares, with `for<'a>`.
    declared: Vec<Lifetime>,
    /// Whether the type has an `impl Trait`, which only a function signature can write.
    is_opaque: bool,
}

impl<'a> OutsideMethod<'a> {
    fn new(self_ty: &'a Type) -> Self {
        Self {
            self_ty,
            declared: Vec::new(),
            is_opaque: false,
        }
    }

    /// Visits a part of the type in which `lifetimes` are declared.
    fn with_lifetimes(
        &mut self,
        lifetimes: Option<&BoundLifetimes>,
        visit: impl FnOnce(&mut Self),
    ) {
        let outer = self.declared.len();
        let parameters = lifetimes.into_iter().flat_map(|bound| &bound.lifetimes);

        self.declared
            .extend(parameters.filter_map(|parameter| match parameter {
                GenericParam::Lifetime(parameter) => Some(parameter.lifetime.clone()),
                _ => None,
            }));
        visit(self);
        self.declared.truncate(outer);
    }
}

impl VisitMut for OutsideMethod<'_> {
    fn visit_type_mut(&mut self, ty: &mut Type) {
        if let Type::Path(path) = ty
            && path.qself.is_none()
            && path.path.is_ident("Self")
        {
            *ty = self.self_ty.clone();
        }

        visit_mut::visit_type_mut(self, ty);
    }

    fn visit_type_path_mut(&mut self, ty: &mut TypePath) {
        let starts_with_self = ty.qself.is_none()
            && ty.path.leading_colon.is_none()
            && ty.path.segments.len() > 1
            && ty.path.segments[0].ident == "Self";

        if starts_with_self {
            let mut path = ty.path.clone();

            path.leading_colon = Some(Default::default());
            path.segments = path.segments.into_iter().skip(1).collect();
            ty.path = path;
            ty.qself = Some(QSelf {
                lt_token: Default::default(),
                ty: Box::new(self.self_ty.clone()),
                position: 0,
                as_token: None,
                gt_token: Default::default(),
            });
        }

        visit_mut::visit_type_path_mut(self, ty);
    }

    fn visit_type_impl_trait_mut(&mut self, ty: &mut TypeImplTrait) {
        self.is_opaque = true;

        visit_mut::visit_type_impl_trait_mut(self, ty);
    }

    fn visit_type_bare_fn_mut(&mut self, ty: &mut TypeBareFn) {
        let lifetimes = ty.lifetimes.clone();

        self.with_lifetimes(lifetimes.as_ref(), |outside| {
            visit_mut::visit_type_bare_fn_mut(outside, ty);
        });
    }

    fn visit_trait_bound_mut(&mut self, bound: &mut TraitBound) {
        let lifetimes = bound.lifetimes.clone();

        self.with_lifetimes(lifetimes.as_ref(), |outside| {
            visit_mut::visit_trait_bound_mut(outside, bound);
        });
    }

    fn visit_lifetime_mut(&mut self, lifetime: &mut Lifetime) {
        if lifetime.ident != "_" && !self.declared.contains(lifetime) {
            lifetime.ident = Ident::new("static", lifetime.ident.span());
        }
    }
}

#[cfg(test)]
mod tests;
