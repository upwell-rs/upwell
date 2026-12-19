use upwell_test_utils::protocol::TestRequest;
use upwell::scope;
use upwell::scope::Root;

#[scope(parents = [Root], children = [TestRequest], children = [TestRequest])]
struct Session;

fn main() {}
