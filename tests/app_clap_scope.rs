#![cfg(feature = "cli")]

use upwell::app;
use upwell::clap;

app! {
    app FirstClapApplication {
        name: "first-clap-application",
        protocol: (),
    }
}

app! {
    app SecondClapApplication {
        name: "second-clap-application",
        protocol: (),
    }
}

#[test]
fn two_apps_and_an_explicit_clap_import_share_a_module() {
    use clap::CommandFactory as _;

    let first = FirstClapApplicationCli::command();
    let second = SecondClapApplicationCli::command();

    assert_eq!(first.get_name(), "first-clap-application");
    assert_eq!(second.get_name(), "second-clap-application");
}
