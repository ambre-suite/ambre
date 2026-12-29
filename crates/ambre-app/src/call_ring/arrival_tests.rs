use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A new tab reads what the page before it left, once. A channel
/// its user is not in joins nothing, and neither does a later listing.
#[wasm_bindgen_test]
fn a_new_tab_takes_its_call_once() {
    let (channel, call) = (Id::<Channel>::mint(), Id::<Call>::mint());
    let left = Arrival {
        channel,
        call: Some(call),
    };
    assert_eq!(take_if(|_| true), None, "a tab a user opened joins nothing");
    keep(left);
    assert_eq!(take_if(|at| at == channel), Some(left));
    assert_eq!(take_if(|_| true), None, "a reload joins nothing");
    keep(left);
    assert_eq!(take_if(|_| false), None, "a channel the user left");
    assert_eq!(take_if(|_| true), None, "it is dropped for good");
    let writes = Arrival {
        channel,
        call: None,
    };
    keep(writes);
    assert_eq!(take_if(|_| true), Some(writes));
}
