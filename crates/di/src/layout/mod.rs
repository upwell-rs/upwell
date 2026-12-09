//! Prepared slot layouts: the dense construction plan of one scope, fixed when a runtime
//! generation is prepared.
//!
//! A layout lists every component the scope holds in one topological order and resolves
//! each eager dependency edge to a [`DepRef`] once, so opening the scope builds its slots
//! without selecting providers.

mod contextual;
mod dep_ref;
mod entry_params;
mod entry_plan;
mod kind;
mod planner;
mod positions;
mod replan;
mod selected;
mod slot_layout;
mod slot_selection;
#[cfg(test)]
mod tests;

pub(crate) use dep_ref::{
    DepRef, PlannedDependency, ProvidedRef, RootTarget, SlotRef, TransientPlan,
};
pub(crate) use entry_params::EntryParam;
pub use entry_plan::{EntryPlan, UnplannedConstruction};
pub(crate) use kind::ContainerKind;
pub(crate) use positions::SlotPositions;
pub(crate) use selected::{SelectedMany, SelectedSource, SelectedSources};
pub use slot_layout::SlotLayout;
pub(crate) use slot_layout::{ProviderSlot, SlotIdx, SlotSpec};
pub(crate) use slot_selection::EagerSelection;
