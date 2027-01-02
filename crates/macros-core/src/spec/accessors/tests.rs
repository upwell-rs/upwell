use syn::parse_quote;

use super::*;

/// The methods of a client of a spec that extends `extended`.
fn surface(extended: Path) -> ClientSurface {
    ClientSurface::new(&[extended]).expect("the path names an accessor")
}

/// The accessor of the client of `extended` on `AdminApiClientAt`, as text.
fn accessor_impls(extended: Path) -> String {
    generic_accessor_impls(extended, &Generics::default())
}

/// The accessor of the client of `extended` on `AdminApiClientAt`, whose trait has the parameters
/// `generics`, as text.
fn generic_accessor_impls(extended: Path, generics: &Generics) -> String {
    surface(extended)
        .accessor_impls(&parse_quote!(AdminApiClientAt), generics, &Paths::upwell())
        .expect("there is an accessor")
        .to_string()
}

/// The error for a client of a spec that extends `extends`.
fn rejection(extends: &[Path]) -> String {
    ClientSurface::new(extends)
        .err()
        .expect("the accessors are rejected")
        .to_string()
}

#[test]
fn an_accessor_borrows_the_transport_for_the_client_beside_the_written_path() {
    let expected = quote! {
        #[allow(dead_code)]
        impl<__UpwellInstance, __UpwellTransport> AdminApiClientAt<__UpwellInstance, __UpwellTransport> {
            #[doc = " The client of the extended spec `HealthApi`, over the same transport."]
            pub fn health_api(&self) -> super::health::HealthApiClient<__UpwellTransport, &__UpwellTransport> {
                <super::health::HealthApiClient<__UpwellTransport, &__UpwellTransport> as ::upwell::spec::SpecClient<__UpwellTransport>>::over(&self.0)
            }
        }

        #[allow(dead_code)]
        impl<'__upwell_transport, __UpwellInstance, __UpwellTransport> AdminApiClientAt<__UpwellInstance, __UpwellTransport, &'__upwell_transport __UpwellTransport> {
            #[doc = " The client of the extended spec `HealthApi`, over the same transport."]
            pub fn health_api(&self) -> super::health::HealthApiClient<__UpwellTransport, &'__upwell_transport __UpwellTransport> {
                <super::health::HealthApiClient<__UpwellTransport, &'__upwell_transport __UpwellTransport> as ::upwell::spec::SpecClient<__UpwellTransport>>::over(self.0)
            }
        }
    };

    assert_eq!(
        accessor_impls(parse_quote!(super::health::HealthApi)),
        expected.to_string()
    );
}

#[test]
fn the_accessor_of_a_generic_spec_keeps_the_arguments_but_not_the_constraints() {
    let expected = quote! {
        #[doc = " The client of the extended spec `Crud`, over the same transport."]
        pub fn crud(&self) -> CrudClient<User, 4, __UpwellTransport, &__UpwellTransport>
    };

    assert!(accessor_impls(parse_quote!(Crud<User, 4, Item = u8>)).contains(&expected.to_string()));
}

#[test]
fn the_accessors_of_a_generic_client_are_for_every_parameter() {
    let item: syn::ItemTrait = parse_quote!(
        trait AdminApi<T: Clone, const N: usize>
        where
            T: Send,
        {
        }
    );
    let impls = generic_accessor_impls(parse_quote!(Crud<T>), &item.generics);

    for expected in [
        quote! {
            impl<T: Clone, const N: usize, __UpwellInstance, __UpwellTransport>
                AdminApiClientAt<T, N, __UpwellInstance, __UpwellTransport>
            where
                T: Send,
        },
        quote! {
            impl<'__upwell_transport, T: Clone, const N: usize, __UpwellInstance, __UpwellTransport>
                AdminApiClientAt<T, N, __UpwellInstance, __UpwellTransport, &'__upwell_transport __UpwellTransport>
            where
                T: Send,
        },
    ] {
        assert!(
            impls.contains(&expected.to_string()),
            "{expected} in {impls}"
        );
    }
}

#[test]
fn a_client_without_extended_specs_has_no_accessors() {
    let surface = ClientSurface::new(&[]).expect("there is no name to take");

    assert!(
        surface
            .accessor_impls(
                &parse_quote!(AdminApiClientAt),
                &Generics::default(),
                &Paths::upwell()
            )
            .is_none()
    );
}

#[test]
fn an_accessor_named_like_a_keyword_is_raw() {
    let expected =
        quote!(pub fn r#match(&self) -> MatchClient<__UpwellTransport, &__UpwellTransport>)
            .to_string();

    assert!(accessor_impls(parse_quote!(Match)).contains(&expected));
}

#[test]
fn an_argument_of_an_extended_spec_cannot_name_self() {
    for extended in [
        parse_quote!(Crud<Self>),
        parse_quote!(Crud<Vec<Self::Item>>),
        parse_quote!(Crud<{ Self::SIZE }>),
    ] {
        assert_eq!(
            rejection(&[extended]),
            "the client of an extended spec is named outside the trait and cannot use `Self`; \
             use a type parameter of the trait instead"
        );
    }

    assert!(ClientSurface::new(&[parse_quote!(Crud<u8, Item = Self>)]).is_ok());
}

#[test]
fn a_client_path_renames_the_spec_and_moves_its_arguments_out() {
    let spec = parse_quote!(specs::Crud<User, 4, Item = u8>);

    let (client, moved) = client_path(&spec, client_ident, "no `Self`").expect("no `Self`");

    assert_eq!(
        quote!(#client<#(#moved),*>).to_string(),
        quote!(specs::CrudClient<User, 4>).to_string()
    );
}

#[test]
fn a_client_path_rejects_self_with_the_diagnostic_of_the_caller() {
    let spec = parse_quote!(Crud<Vec<Self>>);
    let error = client_path(&spec, client_ident, "no `Self`")
        .err()
        .expect("the argument is rejected");

    assert_eq!(error.to_string(), "no `Self`");
}

#[test]
fn a_spec_whose_name_gives_no_accessor_is_rejected() {
    assert_eq!(
        rejection(&[parse_quote!(health::Super)]),
        "`Super` gives no name for the accessor of its client; import it and its client under \
         other names"
    );
}

#[test]
fn an_accessor_cannot_take_the_name_of_the_constructor() {
    assert_eq!(
        rejection(&[parse_quote!(New)]),
        "the client of a spec already has a method `new`; import `New` and its client under other \
         names"
    );
}

#[test]
fn two_accessors_cannot_have_one_name() {
    assert_eq!(
        rejection(&[parse_quote!(a::HealthApi), parse_quote!(b::HealthApi)]),
        "the client of a spec already has a method `health_api` for the extended spec \
         `HealthApi`; import `HealthApi` and its client under other names"
    );
}

#[test]
fn an_operation_cannot_take_the_name_of_an_accessor() {
    let surface = surface(parse_quote!(HealthApi));
    let op = parse_quote!(check);
    let error = surface
        .check_operation(&op, &parse_quote!(r#health_api))
        .expect_err("the name is taken");

    assert!(surface.check_operation(&op, &op).is_ok());
    assert_eq!(
        error.to_string(),
        "the client of a spec has its own method `health_api` for the extended spec `HealthApi`; \
         rename the operation"
    );
}
