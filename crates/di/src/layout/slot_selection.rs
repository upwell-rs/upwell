//! The slots of a scope a dependency edge reaches: those runtime selection picks for its
//! target under the edge's own resolution mode, and every slot of the scope they depend on.

use std::any::TypeId;

use upwell_core::{Cardinality, ResolutionMode, ScopeKey};

use super::{DepRef, SlotIdx, SlotLayout};
use crate::registry::ProviderSelectionModel;
use crate::registry::selection::selects_direct_component;

/// The runtime provider selection slots are planned with: selection from the layout's scope,
/// over the scopes `can_access` lets a consumer reach. Each edge is selected with its own
/// resolution mode.
pub(crate) struct EagerSelection<'a> {
    pub(crate) selection: &'a ProviderSelectionModel,
    pub(crate) can_access: &'a dyn Fn(ScopeKey, ScopeKey) -> bool,
}

impl SlotLayout {
    /// Calls `visit` with each slot of this scope that holds `target`: its own slot, or
    /// every provider of the trait it names.
    pub(crate) fn for_each_target_slot(&self, target: TypeId, mut visit: impl FnMut(SlotIdx)) {
        match self.slot_of(target) {
            Some(slot) => visit(slot),
            None => {
                for provider in self.providers_of(target) {
                    visit(provider.at.slot);
                }
            }
        }
    }

    /// Calls `visit` with each slot of this scope a `resolution` dependency on `target`
    /// resolves to: its concrete slot, unless `qualifier` is set; the providers `selector`
    /// picks that live in this scope, one for a single value or the winner of each qualifier
    /// for a keyed map; or every provider of a collection.
    ///
    /// `resolution` is the edge's own mode, so a deferred edge reaches the scoped provider
    /// validation selected for it rather than a transient primary an eager edge would take.
    pub(crate) fn for_each_selected_slot(
        &self,
        selector: &EagerSelection<'_>,
        target: TypeId,
        qualifier: Option<&str>,
        cardinality: Cardinality,
        resolution: ResolutionMode,
        mut visit: impl FnMut(SlotIdx),
    ) {
        if selects_direct_component(qualifier)
            && let Some(slot) = self.slot_of(target)
        {
            return visit(slot);
        }

        let selected = match cardinality {
            Cardinality::One => selector
                .selection
                .select_runtime_one(
                    target,
                    qualifier,
                    resolution,
                    self.scope,
                    &selector.can_access,
                )
                .into_iter()
                .collect(),
            Cardinality::Keyed => selector.selection.select_runtime_keyed(
                target,
                resolution,
                self.scope,
                &selector.can_access,
            ),
            Cardinality::Collection => return self.for_each_target_slot(target, visit),
        };

        for chosen in selected {
            if let Some(slot) = self.slot_of(chosen.provider.concrete_ty.type_id) {
                visit(slot);
            }
        }
    }

    /// Marks `slot` and every slot of this scope it depends on in `included`.
    ///
    /// An edge resolved through its own handle is followed to the slots `selector` picks for
    /// its target here under the edge's resolution mode, so a slot a factory reaches
    /// dynamically or hydrates later is built with it.
    pub(crate) fn include(
        &self,
        selector: &EagerSelection<'_>,
        slot: SlotIdx,
        included: &mut [bool],
    ) {
        if included[slot.index()] {
            return;
        }

        included[slot.index()] = true;

        for dependency in self.spec(slot).dependencies.iter() {
            match &dependency.source {
                DepRef::Unplanned => {
                    self.for_each_selected_slot(
                        selector,
                        dependency.target,
                        dependency.qualifier,
                        dependency.cardinality,
                        dependency.resolution,
                        |target| self.include(selector, target, included),
                    );
                }

                DepRef::Contextual => {}

                source => self.include_source(selector, source, included),
            }
        }
    }

    fn include_source(
        &self,
        selector: &EagerSelection<'_>,
        source: &DepRef,
        included: &mut [bool],
    ) {
        match source {
            DepRef::Local(at) => self.include(selector, at.slot, included),

            DepRef::Many(provided) => {
                for entry in provided.iter() {
                    self.include_source(selector, &entry.source, included);
                }
            }

            DepRef::Root(_)
            | DepRef::Ancestor { .. }
            | DepRef::Transient(_)
            | DepRef::Absent
            | DepRef::Unplanned
            | DepRef::Contextual => {}
        }
    }
}
