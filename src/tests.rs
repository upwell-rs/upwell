use super::*;

#[test]
fn facade_exposes_core_types() {
    let td = TypeDescriptor::of::<u8>("byte");

    assert_eq!(td.name, "byte");
    assert_eq!(td.type_id, type_id_of::<u8>());
}

#[test]
fn facade_exposes_the_contract_macro() {
    crate::finish!();
}
