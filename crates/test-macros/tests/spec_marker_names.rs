//! The names of the markers in a spec's module, through the test protocol's `#[test_spec]`: a
//! marker named like an item of the prelude, or like the spec's `upwell` root, shadows nothing
//! that the generated code uses.

use upwell::spec::Operation;

/// A spec whose operations have markers named like items of the prelude.
mod prelude {
    use upwell_test_macros::test_spec;

    /// A spec with operations named `send`, `ok` and `some`, and one named like a derive.
    #[allow(dead_code)]
    #[test_spec]
    pub trait PostApi {
        #[op]
        async fn send(&self, letter: String) -> Option<String>;
        #[op]
        async fn ok(&self) -> Result<(), String>;
        #[op]
        async fn some(&self);
        #[op]
        async fn clone(&self);
    }
}

/// A spec whose root has the name of an operation's marker.
mod shadowed {
    use ::upwell as Upwell;
    use upwell_test_macros::test_spec;

    /// A spec with an operation named like its root.
    #[allow(dead_code)]
    #[test_spec(upwell = Upwell)]
    pub trait ShadowApi {
        #[op]
        async fn upwell(&self);
    }
}

#[test]
fn a_marker_named_like_a_prelude_item_does_not_shadow_it() {
    use prelude::post_api::{Clone as CloneOp, Ok as OkOp, Send as SendOp, Some as SomeOp};

    let paths = [
        SendOp::path_for(&1),
        OkOp::path_for(&1),
        SomeOp::path_for(&1),
        CloneOp::path_for(&1),
    ];

    assert_eq!(
        paths,
        [
            "PostApi.send",
            "PostApi.ok",
            "PostApi.some",
            "PostApi.clone"
        ]
        .map(|path| Some(Ok(path)))
    );
}

#[test]
fn a_marker_named_like_the_root_leaves_the_descriptor_reachable() {
    assert_eq!(shadowed::shadow_api::SPEC.id, "shadow_api");
    assert_eq!(shadowed::shadow_api::Upwell::NAME, "upwell");
}
