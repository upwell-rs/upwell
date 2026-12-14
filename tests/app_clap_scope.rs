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
    //! Covers `upwell: self::<module>`, a path relative to the calling module.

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
    //! Covers `upwell: <name>`, a bare name imported by the calling module.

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
    //! Covers `upwell: crate::<path>`, a path rooted at the crate.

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
    //! Covers the default root, with no `upwell:` key.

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

mod function_body_default_root {
    //! Covers the default root, expanded inside a function body.

    #[test]
    fn the_default_root_resolves_in_a_function_body() {
        upwell::app! {
            app LocalDefaultApplication {
                name: "local-default-application",
                protocol: (),
            }
        }

        let command = <LocalDefaultApplicationCli as upwell::clap::CommandFactory>::command();

        assert_eq!(command.get_name(), "local-default-application");
    }
}

mod function_body_self_root {
    //! Covers `upwell: self::<module>`, expanded inside a function body.

    mod fw {
        pub use upwell::*;
    }

    #[test]
    fn a_self_relative_root_resolves_in_a_function_body() {
        upwell::app! {
            app LocalSelfApplication {
                upwell: self::fw,
                name: "local-self-application",
                protocol: (),
            }
        }

        let command = <LocalSelfApplicationCli as upwell::clap::CommandFactory>::command();

        assert_eq!(command.get_name(), "local-self-application");
    }
}

mod function_body_crate_root {
    //! Covers `upwell: crate::<path>`, expanded inside a function body.

    pub mod fw {
        pub use upwell::*;
    }

    #[test]
    fn a_crate_rooted_root_resolves_in_a_function_body() {
        upwell::app! {
            app LocalCrateApplication {
                upwell: crate::function_body_crate_root::fw,
                name: "local-crate-application",
                protocol: (),
            }
        }

        let command = <LocalCrateApplicationCli as upwell::clap::CommandFactory>::command();

        assert_eq!(command.get_name(), "local-crate-application");
    }
}

mod super_rooted {
    //! Covers `upwell: super::<module>`, expanded in a nested module.

    mod fw {
        pub use upwell::*;
    }

    mod nested {
        upwell::app! {
            app SuperRootedApplication {
                upwell: super::fw,
                name: "super-rooted-application",
                protocol: (),
            }
        }

        #[test]
        fn a_super_relative_root_resolves() {
            let command = <SuperRootedApplicationCli as upwell::clap::CommandFactory>::command();

            assert_eq!(command.get_name(), "super-rooted-application");
        }
    }
}

mod function_body_alias_root {
    //! Covers `upwell: <name>` with the alias and an explicit Clap import local to a function body.

    #[test]
    fn two_apps_share_a_function_local_alias_root() {
        use upwell as fw;
        use upwell::clap;

        upwell::app! {
            app FirstAliasApplication {
                upwell: fw,
                name: "first-alias-application",
                protocol: (),
            }
        }

        upwell::app! {
            app SecondAliasApplication {
                upwell: fw,
                name: "second-alias-application",
                protocol: (),
            }
        }

        use clap::CommandFactory as _;

        let first = FirstAliasApplicationCli::command();
        let second = SecondAliasApplicationCli::command();

        assert_eq!(first.get_name(), "first-alias-application");
        assert_eq!(second.get_name(), "second-alias-application");
    }
}
