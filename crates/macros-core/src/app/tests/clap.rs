//! The Clap paths the app expansion emits.

use super::*;

/// The expansion of an app named `name`, as token text.
fn cli_expansion(name: &str) -> String {
    let source = format!("app {name} {{ name: \"example\", protocol: Protocol, }}");
    let input = TokenStream::from_str(&source).expect("test token stream parses");

    expand(parse2::<NamedApp>(input).expect("the app parses")).to_string()
}

#[test]
fn expansion_names_clap_through_the_facade_only() {
    let output = cli_expansion("Example");
    let mut matches = 0;

    for (index, _) in output.match_indices(":: clap") {
        if output[index + ":: clap".len()..].starts_with('_') {
            continue;
        }

        matches += 1;

        assert!(
            output[..index].ends_with("upwell "),
            "root `::clap` path at {index}"
        );
    }

    assert!(matches > 0, "no `:: clap` path found in the expansion");
    assert!(
        output.contains("use :: upwell :: __private :: clap_scope :: * ;"),
        "the Clap scope glob is not rooted at the facade"
    );
}
