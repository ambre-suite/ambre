use super::*;
use std::rc::Rc;
use wasm_bindgen_test::wasm_bindgen_test;

/// `CHROME-633`, audit `W419`: a sign-out in one tab reaches a tab that
/// listens, with why the session ended (`CHROME-678`). A second channel of the same name stands for the other tab,
/// since a channel never hears its own post. A word other than the sign-out
/// leaves the listener in its session.
#[wasm_bindgen_test]
async fn a_sign_out_in_one_tab_reaches_each_other_tab() {
    let left = Rc::new(std::cell::RefCell::new(Vec::new()));
    let counted = left.clone();
    on_exit(move |exit| counted.borrow_mut().push(exit));
    let stranger = web_sys::BroadcastChannel::new(CHANNEL.as_str()).expect("a channel");
    stranger
        .post_message(&wasm_bindgen::JsValue::from_str("something else"))
        .expect("a post");
    announce_exit(Exit::EndedElsewhere);
    announce_exit(Exit::SignedOut);
    // A channel delivers in a later task of the event loop.
    let wait = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 100);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(wait).await;
    stranger.close();
    assert_eq!(
        *left.borrow(),
        [Exit::EndedElsewhere],
        "the tab leaves its session once, for the reason it heard"
    );
}
