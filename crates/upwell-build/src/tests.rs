use super::emit_tooling;

fn emitted(enabled: bool) -> String {
    let mut out = Vec::new();
    emit_tooling(&mut out, enabled).expect("writing to a Vec cannot fail");
    String::from_utf8(out).expect("directives are UTF-8")
}

#[test]
fn registers_the_cfg_without_activating_it_when_tooling_is_off() {
    assert_eq!(
        emitted(false),
        "cargo::rustc-check-cfg=cfg(upwell_tooling)\n"
    );
}

#[test]
fn activates_the_cfg_when_tooling_is_on() {
    assert_eq!(
        emitted(true),
        "cargo::rustc-check-cfg=cfg(upwell_tooling)\ncargo::rustc-cfg=upwell_tooling\n"
    );
}
