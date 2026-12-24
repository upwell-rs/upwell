use super::{CatalogEntry, DescriptorKind};
use crate::descriptor::UpwellDescriptor;
use crate::source::{DescriptorSource, ItemSource};
use crate::types::{TypeDescriptor, type_id_of};

/// The type the test entries describe.
struct Subject;

/// A first test descriptor kind.
#[derive(Clone, Copy)]
struct Alpha(&'static str);

impl UpwellDescriptor for Alpha {}

/// A second test descriptor kind.
#[derive(Clone, Copy)]
struct Beta;

impl UpwellDescriptor for Beta {}

static ALPHA: Alpha = Alpha("alpha");
static BETA: Beta = Beta;

const SUBJECT: TypeDescriptor = TypeDescriptor::of::<Subject>("Subject");

static ALPHA_ENTRY: CatalogEntry = CatalogEntry::new(SUBJECT, "alpha", &ALPHA);
static BETA_ENTRY: CatalogEntry = CatalogEntry::new(SUBJECT, "beta", &BETA);

#[test]
fn downcast_returns_the_descriptor_for_its_own_kind_only() {
    let own = ALPHA_ENTRY.downcast::<Alpha>();
    let other = ALPHA_ENTRY.downcast::<Beta>();

    assert_eq!(own.map(|alpha| alpha.0), Some("alpha"));
    assert!(other.is_none());
}

#[test]
fn kinds_over_one_subject_differ_in_kind_only() {
    assert_eq!(ALPHA_ENTRY.subject.type_id, BETA_ENTRY.subject.type_id);
    assert_eq!(ALPHA_ENTRY.subject.type_id, type_id_of::<Subject>());
    assert_ne!(ALPHA_ENTRY.kind.type_id, BETA_ENTRY.kind.type_id);
    assert_eq!(
        ALPHA_ENTRY.kind.type_id,
        DescriptorKind::of::<Alpha>("alpha").type_id
    );
}

#[test]
fn contributed_at_sets_only_the_contributor() {
    let source = ItemSource {
        location: DescriptorSource {
            file: "src/lib.rs",
            line: 1,
            column: 1,
        },
        module_path: "fixture",
        item: "Subject",
    };

    let contributed = ALPHA_ENTRY.contributed_at(source);

    assert!(ALPHA_ENTRY.contributor.is_none());
    assert_eq!(contributed.contributor, Some(source));
    assert_eq!(contributed.subject.name, ALPHA_ENTRY.subject.name);
    assert_eq!(contributed.subject.type_id, ALPHA_ENTRY.subject.type_id);
    assert_eq!(contributed.kind.name, ALPHA_ENTRY.kind.name);
    assert_eq!(contributed.kind.type_id, ALPHA_ENTRY.kind.type_id);
    assert!(std::ptr::addr_eq(
        contributed.descriptor,
        ALPHA_ENTRY.descriptor
    ));
}
