//! The factory markers an impl-block macro claims: `#[init]` and the transition recipes.

use syn::{Attribute, Ident, ImplItemFn};

use super::init::{self, InitInfo};
use super::recipe::{self, Recipe, RecipeKind};

/// A factory marker the base claims from a method.
pub(super) enum FactoryMarker {
    Init,
    Recipe(RecipeKind),
}

impl FactoryMarker {
    pub(super) fn of(attr: &Attribute) -> Option<Self> {
        if attr.path().is_ident("init") {
            return Some(Self::Init);
        }

        RecipeKind::ALL
            .into_iter()
            .find(|kind| attr.path().is_ident(kind.marker()))
            .map(Self::Recipe)
    }
}

/// The factory markers an impl block claims, with every diagnostic they raised.
#[derive(Default)]
pub(super) struct FactoryClaims {
    pub(super) init: Option<InitInfo>,
    pub(super) recipes: Vec<Recipe>,
    pub(super) errors: Vec<syn::Error>,
}

impl FactoryClaims {
    /// Claims `method` when it carries a factory marker, stripping every such marker and any
    /// `#[hook]` beside it. A malformed claim is recorded rather than returned, so the walk
    /// still strips the rest and the impl block is kept beside the diagnostics.
    pub(super) fn claim(&mut self, method: &mut ImplItemFn, self_ident: &Ident) -> bool {
        let mut markers = take_factory_markers(method).into_iter();
        let Some((marker, attr)) = markers.next() else {
            return false;
        };

        if let Some((_, second)) = markers.next() {
            self.reject(syn::Error::new_spanned(
                second,
                "a method carries at most one of `#[init]`, `#[replace]`, `#[transition]` and `#[hot_update]`",
            ));

            return true;
        }

        if let Some(hook) = take_hook_markers(method).into_iter().next() {
            self.reject(syn::Error::new_spanned(
                hook,
                "a `#[hook]` method cannot also be a factory; move the hook to its own method",
            ));

            return true;
        }

        let claimed = match marker {
            FactoryMarker::Init => self.claim_init(&attr, method),
            FactoryMarker::Recipe(kind) => self.claim_recipe(kind, &attr, method, self_ident),
        };

        if let Err(error) = claimed {
            self.reject(error);
        }

        true
    }

    fn claim_init(&mut self, attr: &Attribute, method: &mut ImplItemFn) -> syn::Result<()> {
        if self.init.is_some() {
            return Err(syn::Error::new_spanned(
                &method.sig,
                "this impl block already has an #[init] constructor",
            ));
        }

        self.init = Some(init::parse_init(attr, method)?);

        Ok(())
    }

    fn claim_recipe(
        &mut self,
        kind: RecipeKind,
        attr: &Attribute,
        method: &ImplItemFn,
        self_ident: &Ident,
    ) -> syn::Result<()> {
        if self.recipes.iter().any(|recipe| recipe.kind == kind) {
            return Err(syn::Error::new_spanned(
                &method.sig,
                format!(
                    "this impl block already has a `#[{}]` recipe",
                    kind.marker()
                ),
            ));
        }

        self.recipes
            .push(recipe::parse(kind, attr, method, self_ident)?);

        Ok(())
    }

    fn reject(&mut self, error: syn::Error) {
        self.errors.push(error);
    }
}

/// Strips every `#[hook]` from `method`, in declaration order.
fn take_hook_markers(method: &mut ImplItemFn) -> Vec<Attribute> {
    let (hooks, kept) = method
        .attrs
        .drain(..)
        .partition(|attr| attr.path().is_ident("hook"));

    method.attrs = kept;

    hooks
}

/// Strips every factory marker from `method`, in declaration order.
fn take_factory_markers(method: &mut ImplItemFn) -> Vec<(FactoryMarker, Attribute)> {
    let mut markers = Vec::new();
    let mut kept = Vec::new();

    for attr in method.attrs.drain(..) {
        match FactoryMarker::of(&attr) {
            Some(marker) => markers.push((marker, attr)),

            None => kept.push(attr),
        }
    }

    method.attrs = kept;

    markers
}
