use wasm_bindgen_test::wasm_bindgen_test;

use super::super::FrameHost;
use super::super::cell::tests::frame_host;
use super::*;

fn carrying(text: &str) -> Rc<ClipboardBlob> {
    Rc::new(ClipboardBlob {
        text: text.to_owned(),
        ..ClipboardBlob::default()
    })
}

fn waiting(host: &mut FrameHost) -> usize {
    host.held_pastes().0.len()
}

/// `UI-THREAD-083`: a key and a press land a held paste before the view hears
/// them. The release of the paste chord and a pointer that travels leave it to
/// its read.
#[wasm_bindgen_test]
fn an_input_that_moves_the_caret_lands_a_held_paste_first() {
    let mut host = frame_host(ambre_canvas::NoticePublisher::new());
    let key = ambre_chrome::commands::Key::ArrowDown;
    let at = ambre_core::Point::new(ambre_core::Px::new(1.0), ambre_core::Px::new(1.0));
    let mods = ambre_chrome::commands::ModifierKeys::NONE;
    let still = [InputEvent::KeyUp { key }, InputEvent::PointerMove { at }];
    let moving = [
        InputEvent::Key { key, mods },
        InputEvent::PointerDown {
            at,
            button: ambre_canvas::PointerButton::Primary,
            mods,
        },
    ];
    for ev in &moving {
        host.held_pastes().hold(carrying("x"));
        for ev in &still {
            let _ = host.handle_input(ev);
        }
        assert_eq!(waiting(&mut host), 1, "the read still owns the paste");
        let _ = host.handle_input(ev);
        assert_eq!(waiting(&mut host), 0, "the input landed it");
    }
}

/// `UI-THREAD-085`: a paste only the read can serve outlives a key. It is
/// refused aloud when its document leaves.
#[wasm_bindgen_test]
fn a_held_paste_with_nothing_to_insert_is_refused_when_its_document_leaves() {
    let notices = ambre_canvas::NoticePublisher::new();
    let mut host = frame_host(notices.clone());
    host.held_pastes().hold(carrying(""));
    let _ = host.handle_input(&InputEvent::Text {
        text: "a".to_owned(),
    });
    assert_eq!(waiting(&mut host), 1, "a drawing waits for its bytes");
    host.set_document(ambre_core::Id::mint());
    assert_eq!(waiting(&mut host), 0);
    assert_eq!(notices.take().len(), 1, "the user is told");
}
