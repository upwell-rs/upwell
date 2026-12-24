use super::*;

#[test]
fn only_concrete_arc_targets_are_checked_at_compile_time() {
    let paths = Paths::upwell();
    let checked = |ty: Type| parameter_bound(&ty, &paths).map(|tokens| tokens.to_string());

    assert_eq!(
        checked(syn::parse_quote!(Arc<Db>)).as_deref(),
        Some(
            ":: upwell :: Wiring : :: upwell :: Provided << Arc < Db > as :: upwell :: Injectable > :: Target >"
        )
    );
    assert_eq!(checked(syn::parse_quote!(Arc<dyn Store>)), None);
    assert_eq!(checked(syn::parse_quote!(Cfg<Limits>)), None);
    assert_eq!(checked(syn::parse_quote!(Option<Arc<Db>>)), None);
    assert_eq!(checked(syn::parse_quote!(Vec<Arc<dyn Store>>)), None);
}
