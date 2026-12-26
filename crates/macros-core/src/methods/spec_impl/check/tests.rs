use quote::quote;
use syn::parse_quote;

use super::*;

/// The checks of an impl of the spec at `spec` for the protocol `rpc`.
fn checks(spec: &Path) -> SpecChecks {
    spec_checks(
        spec,
        &parse_quote!(self::Ledger),
        &parse_quote!("rpc"),
        &Paths::upwell(),
    )
}

#[test]
fn the_spec_its_protocol_and_its_server_feature_are_checked() {
    let checks = checks(&parse_quote!(specs::LedgerApi));

    assert_eq!(checks.descriptor, "__UPWELL_SPEC");
    assert_eq!(
        checks.items.to_string(),
        quote! {
            const __UPWELL_SPEC: &::upwell::spec::SpecDescriptor =
                <self::Ledger as specs::LedgerApi>::__UPWELL_SPEC;
            const _: () = ::upwell::spec::__private::assert_protocol(
                __UPWELL_SPEC,
                "specs::LedgerApi",
                "rpc"
            );
            const _: () = ::core::assert!(
                <self::Ledger as specs::LedgerApi>::__UPWELL_SERVER,
                "enable the `server` feature of the crate that defines the spec `specs::LedgerApi`"
            );
        }
        .to_string()
    );
}

#[test]
fn the_checks_point_at_the_name_of_the_trait() {
    let spec: Path = syn::parse_str("specs::LedgerApi").expect("a path");
    let name = spec.segments.last().expect("a path has a name");
    let expected = format!("{:?}", name.ident.span());

    assert_eq!(format!("{:?}", trait_span(&spec)), expected);
    assert_eq!(format!("{:?}", checks(&spec).descriptor.span()), expected);
}
