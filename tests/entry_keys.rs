//! Entry keys derived from Rust names that are not already `snake_case`.

#![allow(non_snake_case)]

use upwell::entry;
use upwell_test_utils::protocol::{TestApp as App, TestRequest};

/// An entry whose camel-case name still forms an entry key.
#[entry(scope = TestRequest)]
async fn pingAll() {}

/// An entry named by a raw identifier forms its key without the prefix.
#[entry(scope = TestRequest)]
async fn r#type() {}

#[test]
fn handler_names_normalize_into_entry_keys() {
    let prepared = App::builder("entry-keys-test")
        .auto_discover()
        .prepare()
        .expect("app prepares");

    let keys = prepared
        .entries()
        .entries()
        .iter()
        .map(|entry| entry.key.as_str())
        .collect::<Vec<_>>();

    assert_eq!(keys, ["app/ping_all", "app/type"]);
}
