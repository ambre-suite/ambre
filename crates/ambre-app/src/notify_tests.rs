use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A granted permission raises, and a refused one raises nothing (the
/// Murmure notifications spec). An unanswered one is asked once.
#[wasm_bindgen_test]
fn a_refused_permission_raises_nothing_and_an_open_one_is_asked_once() {
    assert_eq!(
        act(NotificationPermission::Granted, Question::Asked),
        Act::Raise
    );
    assert_eq!(
        act(NotificationPermission::Denied, Question::Unasked),
        Act::Nothing
    );
    assert_eq!(
        act(NotificationPermission::Default, Question::Unasked),
        Act::Ask
    );
    assert_eq!(
        act(NotificationPermission::Default, Question::Asked),
        Act::Nothing
    );
}

/// A click on a notification opens its channel at its message (the Murmure
/// notifications spec).
#[wasm_bindgen_test]
fn a_click_on_a_notification_opens_its_message() {
    use ambre_core::id::{Message, Segment};
    let notice = Notice {
        channel_id: Id::<Channel>::mint(),
        at: Some(MessageRef {
            segment: Id::<Segment>::mint(),
            message: Id::<Message>::mint(),
        }),
        title: "general".to_owned(),
    };
    let opened = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = Rc::clone(&opened);
    let shown = raise(
        &notice,
        Rc::new(move |channel, at| seen.borrow_mut().push((channel, at))),
    );
    let shown = shown.expect("the browser builds the notification");
    assert!(opened.borrow().is_empty(), "nothing opens before the click");
    let click = web_sys::Event::new("click").expect("a click");
    let _ = shown.dispatch_event(&click);
    assert_eq!(*opened.borrow(), [(notice.channel_id, notice.at)]);
}
