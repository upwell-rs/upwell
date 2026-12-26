use upwell_test_macros::test_spec;

/// A spec with an operation whose marker would be the descriptor's name.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn s_p_e_c(&self);
}

fn main() {}
