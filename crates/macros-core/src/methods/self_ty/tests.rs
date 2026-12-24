use syn::token::{Group, Paren};
use syn::{Type, TypeGroup, TypeParen, parse_quote};

use super::self_ty_ident;

/// `ty` inside an invisible group, as a `$t:ty` macro fragment arrives.
fn grouped(ty: Type) -> Type {
    Type::Group(TypeGroup {
        group_token: Group::default(),
        elem: Box::new(ty),
    })
}

#[test]
fn a_grouped_or_parenthesized_named_type_has_its_name() {
    let group = grouped(parse_quote!(ledgers::Ledger<u32>));
    let parenthesized = Type::Paren(TypeParen {
        paren_token: Paren::default(),
        elem: Box::new(group.clone()),
    });

    for ty in [group, parenthesized] {
        let ident = self_ty_ident(&ty).expect("the type is named");

        assert_eq!(ident, "Ledger");
    }
}

#[test]
fn a_grouped_unnamed_type_is_rejected() {
    let group = grouped(parse_quote!(&Ledger));

    let error = self_ty_ident(&group).expect_err("a reference has no name");

    assert_eq!(
        error.to_string(),
        "an impl-block macro must be applied to an impl of a named type"
    );
}
