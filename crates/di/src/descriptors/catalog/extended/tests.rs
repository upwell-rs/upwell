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
static RPC_HEALTH: SpecDescriptor = SpecDescriptor::new("health").protocol("rpc");
static HTTP_HEALTH: SpecDescriptor = SpecDescriptor::new("health").protocol("http");
static RPC_ADMIN: SpecDescriptor = SpecDescriptor::new("admin").extends(&[&RPC_HEALTH]);

/// Registers one implementation in the catalog, by hand as a build without `tooling` can.
static CATALOGUED: SpecImplDescriptor = implementation::<Forgetful>(&MIDDLE, "Forgetful");

register!(subject = Forgetful, descriptor = &CATALOGUED);

/// The implementation of `spec` by the type `T`, named `name`.
const fn implementation<T: 'static>(
    spec: &'static SpecDescriptor,
    name: &'static str,
) -> SpecImplDescriptor {
    SpecImplDescriptor::new(spec, TypeDescriptor::of::<T>(name))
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
        implementation::<Complete>(&TOP, "Complete"),
        implementation::<Complete>(&MIDDLE, "Complete"),
        implementation::<Complete>(&OTHER, "Complete"),
        implementation::<Complete>(&BASE, "Complete"),
    ];

    assert!(missing_among(IMPLS.iter()).is_empty());
}

#[test]
fn the_registration_of_another_type_does_not_count() {
    static IMPLS: [SpecImplDescriptor; 3] = [
        implementation::<Forgetful>(&MIDDLE, "Forgetful"),
        implementation::<Complete>(&MIDDLE, "Complete"),
        implementation::<Complete>(&BASE, "Complete"),
    ];

    assert_eq!(
        listed(&missing_among(IMPLS.iter())),
        [("Forgetful", "middle", "base")]
    );
}

#[test]
fn a_spec_extended_through_a_missing_one_is_listed_once() {
    static IMPLS: [SpecImplDescriptor; 1] = [implementation::<Forgetful>(&TOP, "Forgetful")];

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
    static IMPLS: [SpecImplDescriptor; 3] = [
        implementation::<Forgetful>(&TOP, "Forgetful"),
        implementation::<Forgetful>(&MIDDLE, "Forgetful"),
        implementation::<Forgetful>(&OTHER, "Forgetful"),
    ];

    assert_eq!(
        listed(&missing_among(IMPLS.iter())),
        [
            ("Forgetful", "middle", "base"),
            ("Forgetful", "other", "base"),
        ]
    );
}

#[test]
fn a_spec_of_another_protocol_does_not_stand_in_for_the_extended_one() {
    static IMPLS: [SpecImplDescriptor; 2] = [
        implementation::<Forgetful>(&RPC_ADMIN, "Forgetful"),
        implementation::<Forgetful>(&HTTP_HEALTH, "Forgetful"),
    ];

    assert_eq!(
        listed(&missing_among(IMPLS.iter())),
        [("Forgetful", "admin", "health")]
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
