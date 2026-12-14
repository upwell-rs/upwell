//! Generated Clap access must work beside a user import and for every `upwell:` path form.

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

mod relative_module_root {
    mod fw {
        pub use upwell::*;
    }

    upwell::app! {
        app SelfRootedApplication {
            upwell: self::fw,
            name: "self-rooted-application",
            protocol: (),
        }
    }

    #[test]
    fn a_self_relative_root_resolves() {
        let command = <SelfRootedApplicationCli as upwell::clap::CommandFactory>::command();

        assert_eq!(command.get_name(), "self-rooted-application");
    }
}

mod bare_alias_root {
    use upwell as fw;

    upwell::app! {
        app AliasRootedApplication {
            upwell: fw,
            name: "alias-rooted-application",
            protocol: (),
        }
    }

    #[test]
    fn a_bare_alias_root_resolves() {
        let command = <AliasRootedApplicationCli as upwell::clap::CommandFactory>::command();

        assert_eq!(command.get_name(), "alias-rooted-application");
    }
}

mod crate_rooted {
    pub mod fw {
        pub use upwell::*;
    }

    mod nested {
        upwell::app! {
            app CrateRootedApplication {
                upwell: crate::crate_rooted::fw,
                name: "crate-rooted-application",
                protocol: (),
            }
        }

        #[test]
        fn a_crate_relative_root_resolves() {
            let command = <CrateRootedApplicationCli as upwell::clap::CommandFactory>::command();

            assert_eq!(command.get_name(), "crate-rooted-application");
        }
    }
}

mod default_root {
    upwell::app! {
        app DefaultRootedApplication {
            name: "default-rooted-application",
            protocol: (),
        }
    }

    #[test]
    fn the_default_root_resolves() {
        let command = <DefaultRootedApplicationCli as upwell::clap::CommandFactory>::command();

        assert_eq!(command.get_name(), "default-rooted-application");
    }
}
