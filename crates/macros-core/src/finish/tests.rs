use super::*;

fn folder(input: TokenStream) -> Result<Option<PathBuf>, String> {
    syn::parse2::<Finish>(input)
        .map(|finish| finish.contract)
        .map_err(|error| error.to_string())
}

#[test]
fn the_folder_is_optional() {
    assert_eq!(folder(quote!()), Ok(None));
    assert_eq!(
        folder(quote!(contract = "../client/contract",)),
        Ok(Some(PathBuf::from("../client/contract")))
    );
}

#[test]
fn other_arguments_are_errors() {
    assert_eq!(
        folder(quote!(folder = "contract")),
        Err("unknown argument `folder`, expected one of: contract".to_owned())
    );
    assert!(folder(quote!(contract = contract)).is_err());
    assert!(folder(quote!(contract = "a", contract = "b")).is_err());
}

#[test]
fn the_folder_is_relative_to_the_package() {
    for path in ["", "/contract"] {
        let error = syn::parse2::<Finish>(quote!(contract = #path)).expect_err("not a folder");

        assert!(
            error.to_string().starts_with("expected a folder relative"),
            "for `{path}`: {error}"
        );
    }
}

#[test]
fn nothing_is_written_outside_a_build() {
    let tokens = expand(&Finish::default()).to_string();

    assert_eq!(
        tokens,
        quote!(
            const _: &[&[u8]] = &[];
        )
        .to_string()
    );
}
