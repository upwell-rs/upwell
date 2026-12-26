use upwell_core::{DescriptorSource, ItemSource, TypeDescriptor};
use upwell_spec::SpecDescriptor;

use super::*;
use crate::catalog::register;

/// The users of an application.
struct Users;

/// The orders of an application.
struct Orders;

/// The invoices of an application.
struct Invoices;

static CRUD: SpecDescriptor = SpecDescriptor::new("crud").name("Crud").protocol("rpc");
static NEXT_CRUD: SpecDescriptor = SpecDescriptor::new("crud").version("2").protocol("rpc");
static HTTP_CRUD: SpecDescriptor = SpecDescriptor::new("crud").protocol("http");
static HEALTH: SpecDescriptor = SpecDescriptor::new("health").protocol("rpc");
static OTHER_NAME_HEALTH: SpecDescriptor = SpecDescriptor::new("health")
    .name("Liveness")
    .protocol("rpc");
static OTHER_CRATE_HEALTH: SpecDescriptor = SpecDescriptor::new("health")
    .protocol("rpc")
    .defined_in("other", "1.0.0");

/// The specs of this module's catalog entries, which other tests do not register.
static SHARED: SpecDescriptor = SpecDescriptor::new("shared").name("Shared");

static SHARED_USERS: SpecImplDescriptor = implementation::<Users>(&SHARED, "Users");
static SHARED_ORDERS: SpecImplDescriptor =
    implementation::<Orders>(&SHARED, "Orders").with_source(ItemSource::new(
        DescriptorSource::new("src/orders.rs", 12, 1),
        "app",
        "Orders",
    ));

register!(subject = Users, descriptor = &SHARED_USERS);
register!(subject = Orders, descriptor = &SHARED_ORDERS);

/// The implementation of `spec` by the type `T`, named `name`, at the spec's own address.
const fn implementation<T: 'static>(
    spec: &'static SpecDescriptor,
    name: &'static str,
) -> SpecImplDescriptor {
    SpecImplDescriptor::new(spec, TypeDescriptor::of::<T>(name))
}

/// The types and the address of every pair among `implementations`, sorted.
fn listed(
    implementations: &'static [SpecImplDescriptor],
) -> Vec<(&'static str, &'static str, &'static str)> {
    let mut pairs: Vec<_> = duplicates_among(implementations.iter())
        .iter()
        .map(|it| {
            let mut subjects = [it.first.subject.name, it.second.subject.name];

            subjects.sort_unstable();

            (subjects[0], subjects[1], it.first.address)
        })
        .collect();

    pairs.sort_unstable();

    pairs
}

#[test]
fn implementations_with_addresses_of_their_own_are_no_duplicates() {
    static IMPLS: [SpecImplDescriptor; 3] = [
        implementation::<Users>(&CRUD, "Users").with_address("users"),
        implementation::<Orders>(&CRUD, "Orders").with_address("orders"),
        implementation::<Invoices>(&CRUD, "Invoices"),
    ];

    assert!(listed(&IMPLS).is_empty());
}

#[test]
fn every_two_implementations_at_one_address_are_listed() {
    static IMPLS: [SpecImplDescriptor; 4] = [
        implementation::<Users>(&CRUD, "Users").with_address("all"),
        implementation::<Orders>(&CRUD, "Orders").with_address("all"),
        implementation::<Orders>(&CRUD, "Orders").with_address("orders"),
        implementation::<Invoices>(&CRUD, "Invoices").with_address("all"),
    ];

    assert_eq!(
        listed(&IMPLS),
        [
            ("Invoices", "Orders", "all"),
            ("Invoices", "Users", "all"),
            ("Orders", "Users", "all"),
        ]
    );
}

#[test]
fn one_type_that_implements_a_spec_twice_at_one_address_is_listed() {
    static IMPLS: [SpecImplDescriptor; 2] = [
        implementation::<Users>(&CRUD, "Users"),
        implementation::<Users>(&CRUD, "Users"),
    ];

    assert_eq!(listed(&IMPLS), [("Users", "Users", "crud")]);
}

#[test]
fn another_spec_version_or_protocol_at_the_address_is_no_duplicate() {
    static IMPLS: [SpecImplDescriptor; 4] = [
        implementation::<Users>(&CRUD, "Users").with_address("api"),
        implementation::<Users>(&NEXT_CRUD, "Users").with_address("api"),
        implementation::<Users>(&HTTP_CRUD, "Users").with_address("api"),
        implementation::<Users>(&HEALTH, "Users").with_address("api"),
    ];

    assert!(listed(&IMPLS).is_empty());
}

#[test]
fn another_spec_of_the_same_id_at_the_address_is_no_duplicate() {
    static IMPLS: [SpecImplDescriptor; 3] = [
        implementation::<Users>(&HEALTH, "Users"),
        implementation::<Orders>(&OTHER_NAME_HEALTH, "Orders"),
        implementation::<Invoices>(&OTHER_CRATE_HEALTH, "Invoices"),
    ];

    assert!(listed(&IMPLS).is_empty());
}

#[test]
fn catalogued_duplicates_are_read_and_described() {
    let duplicates: Vec<_> = duplicate_spec_impls()
        .into_iter()
        .filter(|it| it.first.spec.id == "shared")
        .collect();
    let [duplicate] = duplicates.as_slice() else {
        panic!("one pair has the same address: {duplicates:?}");
    };
    let message = duplicate.to_string();

    assert!(message.starts_with("the implementations of the spec `Shared` by `"));
    assert!(message.contains("tests::Users`"), "{message}");
    assert!(
        message.contains("tests::Orders` (src/orders.rs:12)"),
        "{message}"
    );
    assert!(message.ends_with(
        " are both registered at the address `shared`: give one of them another address"
    ));
}
