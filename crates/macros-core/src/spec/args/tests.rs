use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::ParseStream;
use syn::{Ident, LitStr, Token};

use crate::extend::{NoExt, ParseKeyed};

use super::SpecArgs;

/// A macro extension that accepts one extra key, `wire = ".."`.
#[derive(Default)]
struct Versioned {
    wire: Option<LitStr>,
}

impl ToTokens for Versioned {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for Versioned {
    fn parse_keyed(&mut self, key: &Ident, input: ParseStream) -> syn::Result<bool> {
        if key != "wire" {
            return Ok(false);
        }

        input.parse::<Token![=]>()?;
        self.wire = Some(input.parse()?);

        Ok(true)
    }

    fn expected_keys() -> &'static [&'static str] {
        &["wire"]
    }
}

fn text(value: Option<impl ToTokens>) -> Option<String> {
    value.map(|value| value.to_token_stream().to_string())
}

fn parse_error(input: &str) -> syn::Error {
    match syn::parse_str::<SpecArgs<Versioned>>(input) {
        Ok(_) => panic!("spec arguments unexpectedly parsed"),
        Err(error) => error,
    }
}

#[test]
fn every_common_key_parses() {
    let args: SpecArgs<NoExt> = syn::parse2(quote! {
        id = "ledger", version = "2", name = "Ledger", ops = ledger_ops,
        extends(HealthApi), upwell = ::fork, crate = ::plugin,
    })
    .expect("spec arguments parse");

    assert_eq!(text(args.id), Some(quote!("ledger").to_string()));
    assert_eq!(text(args.version), Some(quote!("2").to_string()));
    assert_eq!(text(args.name), Some(quote!("Ledger").to_string()));
    assert_eq!(text(args.ops), Some(quote!(ledger_ops).to_string()));
    assert_eq!(args.extends.len(), 1);
    assert_eq!(text(args.upwell), Some(quote!(::fork).to_string()));
    assert_eq!(text(args.krate), Some(quote!(::plugin).to_string()));
}

#[test]
fn extends_takes_a_list_of_paths() {
    let args: SpecArgs<NoExt> = syn::parse_str("extends(a::B, C)").expect("spec arguments parse");
    let extends: Vec<String> = args
        .extends
        .iter()
        .map(|path| path.to_token_stream().to_string())
        .collect();

    assert_eq!(extends, [quote!(a::B).to_string(), quote!(C).to_string()]);
}

#[test]
fn an_extension_key_reaches_the_extension() {
    let args: SpecArgs<Versioned> =
        syn::parse_str("id = \"ledger\", wire = \"v1\"").expect("spec arguments parse");

    assert_eq!(args.ext.wire.map(|wire| wire.value()), Some("v1".into()));
}

#[test]
fn an_unknown_key_lists_the_common_and_extension_keys() {
    let error = parse_error("bogus = 1");

    assert_eq!(
        error.to_string(),
        "unknown argument `bogus`, expected one of: id, version, name, ops, extends, \
         upwell, crate, wire"
    );
}

#[test]
fn a_codec_is_an_argument_of_the_protocol() {
    let error = parse_error("default_codec = codecs::Json");

    assert!(
        error
            .to_string()
            .starts_with("unknown argument `default_codec`")
    );
}

#[test]
fn a_malformed_value_is_reported_at_the_value() {
    let error = parse_error("id = 3");
    let start = error.span().start();

    assert_eq!(error.to_string(), "expected string literal");
    assert_eq!((start.line, start.column), (1, 5));
}

#[test]
fn a_repeated_key_is_rejected_at_the_key() {
    for (key, value) in [
        ("id", "\"a\""),
        ("version", "\"1\""),
        ("name", "\"a\""),
        ("ops", "a"),
        ("upwell", "::a"),
        ("crate", "::a"),
    ] {
        let first = format!("{key} = {value}, ");
        let error = parse_error(&format!("{first}{key} = {value}"));
        let start = error.span().start();

        assert_eq!(error.to_string(), format!("duplicate `{key}` argument"));
        assert_eq!((start.line, start.column), (1, first.len()));
    }
}

#[test]
fn a_second_extends_is_rejected_at_the_key() {
    for input in ["extends(A), extends(B)", "extends(), extends()"] {
        let error = parse_error(input);

        assert_eq!(error.to_string(), "duplicate `extends` argument");
        assert_eq!(
            error.span().start().column,
            input.rfind("extends").expect("the input repeats `extends`")
        );
    }
}

#[test]
fn a_path_repeated_in_extends_is_rejected_at_the_repeat() {
    let error = parse_error("extends(a::B, C, a::B)");

    assert_eq!(error.to_string(), "duplicate path in `extends`");
    assert_eq!(error.span().start().column, 17);
}

#[test]
fn entries_without_a_comma_are_rejected() {
    for input in [
        "id = \"ledger\" version = \"2\"",
        "extends(A) name = \"L\"",
        "wire = \"v1\" id = \"ledger\"",
    ] {
        assert_eq!(parse_error(input).to_string(), "expected `,`");
    }
}
