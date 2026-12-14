use super::*;

#[test]
fn tooling_schema_compatibility_uses_semantic_version_requirements() {
    let document = fixture();
    let envelope = ProbeEnvelope::success(document.clone(), probe_identity());
    let compatible = VersionReq::parse(&format!(
        "^{}.{}",
        TOOLING_SCHEMA_VERSION.major, TOOLING_SCHEMA_VERSION.minor
    ))
    .expect("compatible requirement parses");
    let incompatible = VersionReq::parse(&format!(">={}", TOOLING_SCHEMA_VERSION.major + 1))
        .expect("incompatible requirement parses");

    assert_eq!(document.schema, envelope.schema);
    assert!(document.schema_matches(&compatible));
    assert!(envelope.schema_matches(&compatible));
    assert!(!document.schema_matches(&incompatible));
    assert!(!envelope.schema_matches(&incompatible));
}

fn versions(values: &[&str]) -> Vec<Version> {
    values
        .iter()
        .map(|value| value.parse().expect("test version parses"))
        .collect()
}

#[test]
fn schema_validation_accepts_readable_versions() {
    for version in versions(&["1.0.0", "1.0.0+build.1", "1.1.0"]) {
        let mut document = fixture();
        let mut envelope = ProbeEnvelope::failure(probe_identity(), failure_fixture());

        document.schema = version.clone();
        envelope.schema = version.clone();

        document
            .validate()
            .unwrap_or_else(|error| panic!("schema {version} should be compatible: {error}"));
        envelope
            .validate()
            .unwrap_or_else(|error| panic!("schema {version} should be compatible: {error}"));
    }
}

#[test]
fn schema_validation_rejects_unreadable_versions() {
    for version in versions(&["0.20.0", "1.0.0-rc.1", "1.1.0-rc.1", "2.0.0"]) {
        let mut document = fixture();
        let mut envelope = ProbeEnvelope::failure(probe_identity(), failure_fixture());

        document.schema = version.clone();
        envelope.schema = version.clone();

        assert!(matches!(
            document.validate(),
            Err(ValidationError::IncompatibleSchema { actual, .. }) if actual == version
        ));
        assert!(matches!(
            envelope.validate(),
            Err(ProbeValidationError::IncompatibleSchema { actual, .. }) if actual == version
        ));
    }
}

#[test]
fn framework_version_may_be_a_prerelease() {
    let mut document = ToolingDocument::new(
        "1.0.0-rc.1",
        DocumentIdentity {
            application: String::from("fixture"),
            ..DocumentIdentity::default()
        },
        "test/protocol",
    );

    document.canonicalize();

    let json = document
        .to_canonical_json()
        .expect("document emits canonical JSON");
    let decoded: ToolingDocument = serde_json::from_str(&json).expect("document deserializes");

    assert_eq!(decoded.framework_version, "1.0.0-rc.1");
    assert_eq!(decoded, document);
    decoded.validate().expect("decoded document validates");
}
