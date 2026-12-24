use upwell_test_macros::test_spec;

/// A spec that others extend.
#[test_spec]
trait HealthApi {
    async fn check(&self) -> bool;
}

/// A spec with an operation named like the accessor of the client it extends.
#[test_spec(extends(HealthApi))]
trait AdminApi: HealthApi {
    async fn health_api(&self);
}

/// Specs whose names two accessors or an accessor and a client method would share.
mod named {
    use upwell_test_macros::test_spec;

    /// A spec named like the client's accessor of its transport.
    #[test_spec]
    pub trait Transport {}

    /// A spec named like another one.
    #[test_spec]
    pub trait HealthApi {}
}

/// A spec that extends one whose accessor every client has.
#[test_spec(extends(named::Transport))]
trait CarrierApi: named::Transport {}

/// A spec that extends two specs of one name.
#[test_spec(extends(HealthApi, named::HealthApi))]
trait ProbeApi: HealthApi + named::HealthApi {}

fn main() {}
