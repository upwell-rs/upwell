//! Records that describe a handler block for the contract of its service.
//!
//! A protocol macro checks [`enabled`], describes its operations in a
//! [`ContractRecord`], and adds
//! the result to its output. `cargo upwell contract` reads it from the compiler's output, as
//! [`upwell_contract`] explains. In every other build the macro adds nothing.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::visit_mut::{self, VisitMut};
use syn::{Ident, Lifetime, QSelf, Type, TypePath, TypeReference, parse_quote};
use upwell_contract::{
    CONTRACT_ENV, Contract, ContractError, Marker, Operation, Protocol, record_function,
};

use crate::paths::Paths;

/// Whether this build is for the contract files.
pub fn enabled() -> bool {
    std::env::var_os(CONTRACT_ENV).is_some()
}

/// The description of one handler block, for the protocol `P`.
pub struct ContractRecord<'a, P: Protocol> {
    paths: &'a Paths,
    self_ty: &'a Type,
    self_name: String,
    contract: Contract<P, Marker>,
    markers: TokenStream,
}

impl<'a, P: Protocol> ContractRecord<'a, P> {
    /// Describes the block `impl self_ty` as the service `name`.
    ///
    /// Every block of one service has the same `attributes`.
    pub fn new(paths: &'a Paths, self_ty: &'a Type, name: &str, attributes: P::Service) -> Self {
        Self {
            paths,
            self_ty,
            self_name: quote!(#self_ty).to_string(),
            contract: Contract::new(name, attributes, Vec::new()),
            markers: TokenStream::new(),
        }
    }

    /// Describes a type of the method `operation`, exactly as the method writes it.
    ///
    /// `place` tells the types of one method apart, such as `output`. References become `'static`,
    /// because the type is named outside the method. A type with a lifetime that is left out, such
    /// as `Cow<str>`, does not compile.
    pub fn marker(&mut self, operation: &str, place: &str, ty: &Type) -> Marker {
        let marker = Marker::new([self.self_name.as_str(), operation, place]);
        let function = Ident::new(marker.as_str(), Span::call_site());
        let local_paths = self.paths.core("__private::contract::local_paths");
        let ty = self.outside_method(ty);

        self.markers.extend(quote! {
            #[doc(hidden)]
            fn #function() -> (
                #ty,
                [(); #local_paths(::core::any::type_name::<#ty>(), ::core::module_path!())],
            ) {
                loop {}
            }
        });

        marker
    }

    /// Adds an operation, whose types are markers from [`marker`](Self::marker).
    pub fn operation(&mut self, operation: Operation<P, Marker>) {
        self.contract.operations.push(operation);
    }

    /// Generates the functions that carry the description. They belong beside the `impl` block.
    pub fn into_tokens(self) -> Result<TokenStream, ContractError> {
        let operations = self
            .contract
            .operations
            .iter()
            .map(|operation| operation.name.as_str());
        let name = record_function(std::iter::once(self.self_name.as_str()).chain(operations));
        let function = Ident::new(&name, Span::call_site());
        let record = self.contract.to_json()?;
        let markers = self.markers;

        Ok(quote! {
            #markers

            #[doc(hidden)]
            fn #function() -> &'static str {
                #record
            }
        })
    }

    fn outside_method(&self, ty: &Type) -> Type {
        let mut ty = ty.clone();

        OutsideMethod {
            self_ty: self.self_ty,
        }
        .visit_type_mut(&mut ty);

        ty
    }
}

/// Rewrites a type so that it can stand outside its `impl` block.
struct OutsideMethod<'a> {
    self_ty: &'a Type,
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

    fn visit_type_reference_mut(&mut self, ty: &mut TypeReference) {
        ty.lifetime = Some(parse_quote!('static));

        visit_mut::visit_type_reference_mut(self, ty);
    }

    fn visit_lifetime_mut(&mut self, lifetime: &mut Lifetime) {
        lifetime.ident = Ident::new("static", lifetime.ident.span());
    }
}

#[cfg(test)]
mod tests;
