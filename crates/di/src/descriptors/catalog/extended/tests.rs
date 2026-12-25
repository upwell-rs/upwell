use super::*;
use crate::catalog::register;

/// A type that is registered for a spec and not for the one it extends.
struct Forgetful;

/// A type that is registered for every spec.
struct Complete;

static BASE: SpecDescriptor = SpecDescriptor::new("base");
static OTHER: SpecDescriptor = SpecDescriptor::new("other").extends(&[&BASE]);
static MIDDLE: SpecDescriptor = SpecDescriptor::new("middle").extends(&[&BASE]);
static TOP: SpecDescriptor = SpecDescriptor::new("top").extends(&[&MIDDLE, &OTHER]);

/// Registers one implementation in the catalog, by hand as a build without `tooling` can.
static CATALOGUED: SpecImplDescriptor = forgetful(&MIDDLE);

register!(subject = Forgetful, descriptor = &CATALOGUED);

/// The implementation of `spec` by [`Forgetful`].
const fn forgetful(spec: &'static SpecDescriptor) -> SpecImplDescriptor {
    SpecImplDescriptor::new(spec, TypeDescriptor::of::<Forgetful>("Forgetful"))
}

/// The implementation of `spec` by [`Complete`].
const fn complete(spec: &'static SpecDescriptor) -> SpecImplDescriptor {
    SpecImplDescriptor::new(spec, TypeDescriptor::of::<Complete>("Complete"))
}

/// The type, spec and extended spec of everything in `missing`, sorted.
fn listed(missing: &[MissingExtendedImpl]) -> Vec<(&'static str, &'static str, &'static str)> {
    let mut listed: Vec<_> = missing
        .iter()
        .map(|it| (it.subject.name, it.spec.id, it.extended.id))
        .collect();

    listed.sort_unstable();

    listed
}

#[test]
fn a_type_registered_for_every_extended_spec_misses_none() {
    static IMPLS: [SpecImplDescriptor; 4] = [
        complete(&TOP),
        complete(&MIDDLE),
        complete(&OTHER),
        complete(&BASE),
    ];

    assert!(missing_among(IMPLS.iter()).is_empty());
}

#[test]
fn the_registration_of_another_type_does_not_count() {
    static IMPLS: [SpecImplDescriptor; 3] =
        [forgetful(&MIDDLE), complete(&MIDDLE), complete(&BASE)];

    assert_eq!(
        listed(&missing_among(IMPLS.iter())),
        [("Forgetful", "middle", "base")]
    );
}

#[test]
fn a_spec_extended_through_a_missing_one_is_listed_once() {
    static IMPLS: [SpecImplDescriptor; 1] = [forgetful(&TOP)];

    assert_eq!(
        listed(&missing_among(IMPLS.iter())),
        [
            ("Forgetful", "top", "base"),
            ("Forgetful", "top", "middle"),
            ("Forgetful", "top", "other"),
        ]
    );
}

#[test]
fn a_spec_extended_through_a_registered_one_is_listed_beside_that_one() {
    static IMPLS: [SpecImplDescriptor; 3] =
        [forgetful(&TOP), forgetful(&MIDDLE), forgetful(&OTHER)];

    assert_eq!(
        listed(&missing_among(IMPLS.iter())),
        [
            ("Forgetful", "middle", "base"),
            ("Forgetful", "other", "base"),
        ]
    );
}

#[test]
fn a_catalogued_implementation_is_read_and_described() {
    let missing: Vec<_> = missing_extended_impls()
        .into_iter()
        .filter(|it| it.subject.name == "Forgetful")
        .collect();
    let [missing] = missing.as_slice() else {
        panic!("one implementation is missing: {missing:?}");
    };

    assert_eq!(
        missing.to_string(),
        format!(
            "`{}` implements the spec `middle`, but its implementation of the extended spec `base` \
             is not registered: add the protocol's macro to that `impl` block",
            std::any::type_name::<Forgetful>()
        )
    );
}
