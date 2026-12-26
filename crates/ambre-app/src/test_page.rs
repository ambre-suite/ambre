//! The page the wasm tests share, given back clean to each one.
//!
//! One page runs every test of the crate, and their order follows the hash of
//! the build. A listener or an element one test left would change the next one,
//! in some builds alone. `test_page.js` takes both back between two tests.

use wasm_bindgen::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen(module = "/src/test_page.js")]
extern "C" {
    fn next_test(name: &str);
    fn running_test() -> Option<String>;
}

/// The page hears the line of the harness: the name it holds is the one of
/// this test. A harness that words its line another way fails here.
#[wasm_bindgen_test]
fn the_page_knows_the_test_it_runs() {
    let running = running_test().expect("the harness names its test");
    assert!(
        running.ends_with("the_page_knows_the_test_it_runs"),
        "{running}"
    );
}

/// What a test leaves on the page is gone when the next one starts.
#[wasm_bindgen_test]
fn a_test_leaves_nothing_on_the_page_of_the_next() {
    let window = web_sys::window().unwrap();
    let document = window.document().unwrap();
    let body = document.body().unwrap();
    let running = running_test().expect("the harness names its test");
    let before = (
        body.child_nodes().length(),
        window.location().pathname().unwrap(),
    );

    let heard = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = std::rc::Rc::clone(&heard);
    let hear = Closure::<dyn FnMut()>::new(move || count.set(count.get() + 1));
    let hear = hear.as_ref().unchecked_ref::<js_sys::Function>();
    let press = || {
        let press = web_sys::Event::new("ambre-left").unwrap();
        window.dispatch_event(&press).unwrap();
        document.dispatch_event(&press).unwrap();
        heard.replace(0)
    };
    window
        .add_event_listener_with_callback("ambre-left", hear)
        .unwrap();
    document
        .add_event_listener_with_callback_and_bool("ambre-left", hear, true)
        .unwrap();
    let left = document.create_element("dialog").unwrap();
    body.append_child(&left).unwrap();
    body.set_attribute("data-left", "").unwrap();
    let history = window.history().unwrap();
    history
        .push_state_with_url(&JsValue::NULL, "", Some("/left"))
        .unwrap();
    let storage = window.local_storage().unwrap().unwrap();
    storage.set_item("left", "1").unwrap();
    assert_eq!(press(), 2, "both listeners hear");

    next_test(&running);

    assert_eq!(press(), 0, "no listener of the test before");
    assert!(!left.is_connected());
    assert!(!body.has_attribute("data-left"));
    assert_eq!(storage.get_item("left").unwrap(), None);
    let after = (
        body.child_nodes().length(),
        window.location().pathname().unwrap(),
    );
    assert_eq!(after, before);
}
