//! A crate outside the framework that defines its own descriptor kind with public API only.

use upwell::{Startup, UpwellDescriptor, catalog, component, methods};

/// A descriptor kind of this crate: the team that owns a type.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Owner(pub &'static str);

impl UpwellDescriptor for Owner {
    const KIND: &'static str = "upwell-fixture-descriptor-kind/owner";
}

/// The component the two owners describe, with one hook.
#[component]
pub struct Invoices;

#[methods]
impl Invoices {
    #[hook(Startup)]
    async fn open(&self) {}
}

/// The team that bills the invoices.
pub static BILLING: Owner = Owner("billing");

/// The team that audits the invoices.
pub static AUDIT: Owner = Owner("audit");

catalog::register!(subject = Invoices, descriptor = &BILLING);
catalog::register!(subject = Invoices, descriptor = &AUDIT);
