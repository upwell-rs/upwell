//! Tests of a `SpecClient` written by hand.

use std::rc::Rc;

use super::*;

/// A client written by hand.
struct Handwritten<H>(H);

impl<H: Borrow<u32>> SpecClient<u32> for Handwritten<H> {
    type Holder = H;

    fn over(holder: H) -> Self {
        Self(holder)
    }

    fn transport(&self) -> &u32 {
        self.0.borrow()
    }
}

#[test]
fn a_handwritten_client_is_built_over_every_holder() {
    let shared = Rc::new(7);

    assert_eq!(*Handwritten::over(7).transport(), 7);
    assert!(std::ptr::eq(
        Handwritten::over(Rc::clone(&shared)).transport(),
        &raw const *shared
    ));
    assert!(std::ptr::eq(
        Handwritten::over(&*shared).transport(),
        &raw const *shared
    ));
}
