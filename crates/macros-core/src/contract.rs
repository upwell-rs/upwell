//! Records that describe a handler block for the contract of its service.
//!
//! A protocol macro checks [`enabled`], describes each method of the block with
//! [`ContractRecord::method`], and adds the result to its output. `finish!` reads it from the
//! compiler's output, as [`upwell_contract`] explains. In the normal build of the crate the macro
//! adds nothing.

use std::mem;

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::quote;
use syn::parse::ParseStream;
use syn::punctuated::Punctuated;
use syn::visit_mut::{self, VisitMut};
use syn::{
    Attribute, BoundLifetimes, ExprPath, GenericParam, Generics, Ident, ImplItem, ImplItemFn,
    ItemImpl, Lifetime, Meta, Path, QSelf, Token, TraitBound, Type, TypeBareFn, TypeImplTrait,
    TypePath,
};
use upwell_contract::{
    CONTRACT_ENV, Contract, ContractError, MARKER_SUPPORT_MODULE, Marker, Operation, Protocol,
};

use crate::config;

/// Whether the compiler runs for the contracts of the crate.
#[must_use]
pub fn enabled() -> bool {
    std::env::var_os(CONTRACT_ENV).is_some()
}

/// The description of one handler block, for the protocol `P`.
#[must_use = "`into_tokens` generates the description"]
pub struct ContractRecord<'a, P: Protocol> {
    block: &'a ItemImpl,
    self_name: String,
    trait_name: String,
    name: String,
    attributes: P::Service,
    functions: TokenStream,
}

impl<'a, P: Protocol> ContractRecord<'a, P> {
    /// Describes the block as the service `name`.
    ///
    /// Every block of one service has the same `attributes`.
    pub fn new(block: &'a ItemImpl, name: &str, attributes: P::Service) -> Self {
        let trait_name = trait_of(block).map(config::type_text);

        Self {
            block,
            trait_name: trait_name.unwrap_or_default(),
            self_name: config::type_text(&block.self_ty),
            name: name.to_owned(),
            attributes,
            functions: TokenStream::new(),
        }
    }

    /// Starts to describe `method` as the operation `name`.
    ///
    /// Its `#[cfg]` attributes are copied to the generated functions, because the compiler has not
    /// applied them when an attribute macro sees the block. The operation is left out of the
    /// contract when the method is left out of the app.
    pub fn method(&mut self, name: &str, method: &'a ImplItemFn) -> MethodRecord<'_, 'a, P> {
        let conditions = method.attrs.iter().filter_map(condition);

        MethodRecord {
            name: name.to_owned(),
            method_name: method.sig.ident.to_string(),
            method,
            conditions: quote!(#(#[#conditions])*),
            markers: TokenStream::new(),
            block: self,
        }
    }

    /// Generates the functions that carry the description. They belong beside the `impl` block.
    #[must_use]
    pub fn into_tokens(self) -> TokenStream {
        self.functions
    }
}

/// The description of one method.
#[must_use = "`operation` adds the method to the description"]
pub struct MethodRecord<'r, 'a, P: Protocol> {
    block: &'r mut ContractRecord<'a, P>,
    method: &'a ImplItemFn,
    method_name: String,
    name: String,
    conditions: TokenStream,
    markers: TokenStream,
}

impl<P: Protocol> MethodRecord<'_, '_, P> {
    /// Describes a type exactly as the method writes it.
    ///
    /// `place` tells the types of one method apart, such as `output`. Lifetimes of the method and
    /// its block become `'static`, because the type is named outside them. A type that cannot be
    /// named there, because it has an `impl Trait` or a generic parameter, leaves the service
    /// without a contract.
    #[must_use]
    pub fn marker(&mut self, place: &str, ty: &Type) -> Marker {
        let mut outside = OutsideMethod::new(self.block.block, &self.method.sig.generics);
        let mut named = ty.clone();

        outside.visit_type_mut(&mut named);

        if outside.is_unnameable {
            return Marker::unnameable(&config::type_text(ty));
        }

        let marker = Marker::new(self.parts().into_iter().chain([place]));
        let function = Ident::new(marker.as_str(), Span::call_site());
        let support = Ident::new(MARKER_SUPPORT_MODULE, Span::call_site());
        let conditions = &self.conditions;

        self.markers.extend(quote! {
            #conditions
            #[doc(hidden)]
            fn #function(_: #named) -> [(); crate::#support::Paths::<#named>::LOCAL] {
                loop {}
            }
        });

        marker
    }

    /// Adds the operation that the method handles. Its types are markers from
    /// [`marker`](Self::marker).
    pub fn operation(self, operation: Operation<P, Marker>) -> Result<(), ContractError> {
        let name = upwell_contract::record_function(self.parts());
        let function = Ident::new(&name, Span::call_site());
        let block = self.block;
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

    /// What makes the names of the method's functions unique in its module.
    fn parts(&self) -> [&str; 6] {
        [
            P::NAME,
            &self.block.name,
            &self.block.self_name,
            &self.block.trait_name,
            &self.method_name,
            &self.name,
        ]
    }
}

/// The trait that the block implements.
fn trait_of(block: &ItemImpl) -> Option<&Path> {
    block.trait_.as_ref().map(|(_, path, _)| path)
}

/// The part of an attribute that decides whether its item exists: a `cfg`, or each one in a
/// `cfg_attr`.
fn condition(attribute: &Attribute) -> Option<TokenStream> {
    condition_of(&attribute.meta)
}

fn condition_of(meta: &Meta) -> Option<TokenStream> {
    let Meta::List(list) = meta else {
        return None;
    };

    if list.path.is_ident("cfg") {
        return Some(quote!(#list));
    }

    if !list.path.is_ident("cfg_attr") {
        return None;
    }

    let (predicate, attributes) = list.parse_args_with(parse_cfg_attr).ok()?;
    let conditions: Vec<_> = attributes.iter().filter_map(condition_of).collect();

    (!conditions.is_empty()).then(|| quote!(cfg_attr(#predicate, #(#conditions),*)))
}

/// Splits `predicate, attribute, ...`. The predicate is for the compiler to understand.
fn parse_cfg_attr(
    input: ParseStream<'_>,
) -> syn::Result<(TokenStream, Punctuated<Meta, Token![,]>)> {
    let mut predicate = TokenStream::new();

    while !input.is_empty() && !input.peek(Token![,]) {
        let token: TokenTree = input.parse()?;

        predicate.extend([token]);
    }

    input.parse::<Token![,]>()?;

    Ok((predicate, Punctuated::parse_terminated(input)?))
}

/// Rewrites a type so that it can stand outside its `impl` block.
struct OutsideMethod<'a> {
    block: &'a ItemImpl,
    /// Type and constant parameters of the block and the method.
    parameters: Vec<&'a Ident>,
    /// Lifetimes that the type itself declares, with `for<'a>`.
    declared: Vec<Lifetime>,
    /// Whether the type has an `impl Trait` or one of the parameters.
    is_unnameable: bool,
}

impl<'a> OutsideMethod<'a> {
    fn new(block: &'a ItemImpl, method: &'a Generics) -> Self {
        let parameters = block.generics.params.iter().chain(&method.params);

        Self {
            block,
            parameters: parameters
                .filter_map(|parameter| match parameter {
                    GenericParam::Type(parameter) => Some(&parameter.ident),
                    GenericParam::Const(parameter) => Some(&parameter.ident),
                    GenericParam::Lifetime(_) => None,
                })
                .collect(),
            declared: Vec::new(),
            is_unnameable: false,
        }
    }

    /// Adds the lifetimes that a part of the type declares, and returns how many there were.
    fn declare(&mut self, lifetimes: Option<&BoundLifetimes>) -> usize {
        let outer = self.declared.len();
        let parameters = lifetimes.into_iter().flat_map(|bound| &bound.lifetimes);

        self.declared
            .extend(parameters.filter_map(|parameter| match parameter {
                GenericParam::Lifetime(parameter) => Some(parameter.lifetime.clone()),
                GenericParam::Type(_) | GenericParam::Const(_) => None,
            }));

        outer
    }

    /// Whether the block itself has the constant or type `name`.
    fn declares(&self, name: &Ident) -> bool {
        self.block.items.iter().any(|item| match item {
            ImplItem::Const(item) => item.ident == *name,
            ImplItem::Type(item) => item.ident == *name,
            _ => false,
        })
    }

    /// Turns `Self::Name` into `<Orders>::Name`, or into `<Orders as Trait>::Name` if the block
    /// declares it for a trait.
    fn replace_self(&self, path: &mut Path) -> Option<QSelf> {
        let starts_with_self = path.leading_colon.is_none()
            && path.segments.len() > 1
            && path.segments[0].ident == "Self";

        if !starts_with_self {
            return None;
        }

        let in_trait = trait_of(self.block).filter(|_| self.declares(&path.segments[1].ident));
        let names = mem::take(&mut path.segments).into_iter().skip(1);
        let position = in_trait.map_or(0, |in_trait| in_trait.segments.len());

        path.leading_colon = match in_trait {
            Some(in_trait) => in_trait.leading_colon,
            None => Some(Default::default()),
        };
        path.segments = in_trait
            .into_iter()
            .flat_map(|in_trait| in_trait.segments.iter().cloned())
            .chain(names)
            .collect();

        Some(QSelf {
            lt_token: Default::default(),
            ty: self.block.self_ty.clone(),
            position,
            as_token: in_trait.map(|_| Default::default()),
            gt_token: Default::default(),
        })
    }
}

impl VisitMut for OutsideMethod<'_> {
    fn visit_type_mut(&mut self, ty: &mut Type) {
        if let Type::Path(path) = ty
            && path.qself.is_none()
            && path.path.is_ident("Self")
        {
            *ty = Type::clone(&self.block.self_ty);
        }

        visit_mut::visit_type_mut(self, ty);
    }

    /// Only the block's own trait is known here. A type of another one, such as a supertrait, cannot
    /// be named.
    fn visit_type_path_mut(&mut self, ty: &mut TypePath) {
        if ty.qself.is_none() {
            ty.qself = self.replace_self(&mut ty.path);
            self.is_unnameable |= ty.qself.as_ref().is_some_and(|qself| qself.position == 0);
        }

        visit_mut::visit_type_path_mut(self, ty);
    }

    fn visit_expr_path_mut(&mut self, path: &mut ExprPath) {
        if path.qself.is_none() {
            path.qself = self.replace_self(&mut path.path);
        }

        visit_mut::visit_expr_path_mut(self, path);
    }

    fn visit_path_mut(&mut self, path: &mut Path) {
        let first = path.segments.first().map(|segment| &segment.ident);
        let is_parameter = first.is_some_and(|first| self.parameters.contains(&first));

        self.is_unnameable |= path.leading_colon.is_none() && is_parameter;

        visit_mut::visit_path_mut(self, path);
    }

    fn visit_type_impl_trait_mut(&mut self, _: &mut TypeImplTrait) {
        self.is_unnameable = true;
    }

    fn visit_type_bare_fn_mut(&mut self, ty: &mut TypeBareFn) {
        let outer = self.declare(ty.lifetimes.as_ref());

        visit_mut::visit_type_bare_fn_mut(self, ty);
        self.declared.truncate(outer);
    }

    fn visit_trait_bound_mut(&mut self, bound: &mut TraitBound) {
        let outer = self.declare(bound.lifetimes.as_ref());

        visit_mut::visit_trait_bound_mut(self, bound);
        self.declared.truncate(outer);
    }

    fn visit_lifetime_mut(&mut self, lifetime: &mut Lifetime) {
        if lifetime.ident != "_" && !self.declared.contains(lifetime) {
            lifetime.ident = Ident::new("static", lifetime.ident.span());
        }
    }
}

#[cfg(test)]
mod tests;
