use super::*;

static CRUD: SpecDescriptor = SpecDescriptor::new("crud");

/// An implementation without an address of its own.
struct Plain;

impl SpecInstance for Plain {
    const SPEC: &'static SpecDescriptor = &CRUD;
}

/// An implementation with an address.
struct Users;

impl SpecInstance for Users {
    const SPEC: &'static SpecDescriptor = &CRUD;
    const ADDRESS: &'static str = "users";
}

#[test]
fn an_instance_without_an_address_has_the_id_of_its_spec() {
    assert_eq!(Plain::ADDRESS, "crud");
}

#[test]
fn an_instance_has_the_address_it_gives() {
    assert_eq!(Users::ADDRESS, "users");
    assert_eq!(Users::SPEC.id, "crud");
}
