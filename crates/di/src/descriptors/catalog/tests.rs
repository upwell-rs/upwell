use upwell_core::{DescriptorFor, TypeDescriptor, UpwellDescriptor, type_id_of};

use super::{CATALOG, Catalog, CatalogEntry, entries, lookup, of, register};

/// A subject with descriptors of two kinds, one of them twice.
struct Described;

/// A subject with one entry on each backend, registered without the macro.
struct ByHand;

/// A subject without entries.
struct Unregistered;

/// A subject registered through a path.
struct Pathed;

/// The element of a generic subject.
struct Element;

/// A test descriptor kind.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Label(&'static str);

impl UpwellDescriptor for Label {}

/// Another test descriptor kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Weight(u32);

impl UpwellDescriptor for Weight {}

static FIRST: Label = Label("first");
static SECOND: Label = Label("second");
static WEIGHT: Weight = Weight(7);

register!(subject = Described, kind = "label", descriptor = &FIRST);
register!(subject = Described, kind = "label", descriptor = &SECOND,);
register!(subject = Described, kind = "weight", descriptor = &WEIGHT);
register!(subject = self::Pathed, kind = "label", descriptor = &FIRST);
register!(subject = Vec<Element>, kind = "label", descriptor = &FIRST);

#[linkme::distributed_slice(CATALOG)]
#[allow(unsafe_code)]
static SLICED: CatalogEntry = CatalogEntry::new(
    TypeDescriptor::of::<ByHand>("ByHand"),
    "label",
    &Label("linkme"),
);

inventory::submit! {
    DescriptorFor::<Catalog, CatalogEntry>::new(CatalogEntry::new(
        TypeDescriptor::of::<ByHand>("ByHand"),
        "label",
        &Label("inventory"),
    ))
}

/// The labels registered for `T`, sorted because the catalog has no order.
fn labels<T: 'static>() -> Vec<Label> {
    let mut labels: Vec<Label> = lookup::<T, Label>().copied().collect();

    labels.sort();

    labels
}

/// How many entries of the whole catalog describe `T`.
fn listed<T: 'static>() -> usize {
    entries()
        .filter(|entry| entry.subject.type_id == type_id_of::<T>())
        .count()
}

/// The subject name and the contributor item of every entry that describes `T`.
fn names<T: 'static>() -> Vec<(&'static str, Option<&'static str>)> {
    of::<T>()
        .map(|entry| {
            (
                entry.subject.name,
                entry.contributor.map(|source| source.item),
            )
        })
        .collect()
}

#[test]
fn of_returns_every_entry_of_the_subject_once() {
    let mut kinds: Vec<_> = of::<Described>().map(|entry| entry.kind.name).collect();

    kinds.sort();

    assert_eq!(kinds, ["label", "label", "weight"]);
}

#[test]
fn lookup_returns_every_descriptor_of_the_kind_once() {
    let weights: Vec<_> = lookup::<Described, Weight>().collect();

    assert_eq!(labels::<Described>(), [FIRST, SECOND]);
    assert_eq!(weights, [&WEIGHT]);
}

#[test]
fn entries_lists_every_subject() {
    assert_eq!(listed::<Described>(), 3);
    assert_eq!(listed::<ByHand>(), 2);
}

#[test]
fn entries_of_both_backends_are_found_in_any_build() {
    assert_eq!(labels::<ByHand>(), [Label("inventory"), Label("linkme")]);
}

#[test]
fn a_subject_without_entries_has_none() {
    assert_eq!(of::<Unregistered>().count(), 0);
    assert_eq!(lookup::<Unregistered, Label>().count(), 0);
    assert_eq!(lookup::<ByHand, Weight>().count(), 0);
}

#[test]
fn register_records_the_call_as_the_contributor() {
    let entry = of::<Described>()
        .find(|entry| entry.kind.name == "weight")
        .expect("the weight is registered");
    let contributor = entry
        .contributor
        .expect("register! records its contributor");

    assert_eq!(entry.subject.name, "Described");
    assert_eq!(contributor.item, "Described");
    assert_eq!(contributor.module_path, module_path!());
    assert_eq!(contributor.location.file, file!());
}

#[test]
fn register_names_a_subject_as_it_is_written() {
    assert_eq!(names::<Pathed>(), [("self::Pathed", Some("self::Pathed"))]);
    assert_eq!(
        names::<Vec<Element>>(),
        [("Vec<Element>", Some("Vec<Element>"))]
    );
}
