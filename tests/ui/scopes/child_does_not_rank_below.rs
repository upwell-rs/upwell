use upwell_test_utils::protocol::TestRequest;
use upwell::scope;
use upwell::scope::Root;

#[scope(parents = [Root], rank = 50, children = [TestRequest])]
struct Session;

fn main() {}
