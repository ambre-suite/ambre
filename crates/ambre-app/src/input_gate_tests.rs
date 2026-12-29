use super::{HELD, Held, InputGate, Typed};
use ambre_canvas::InputEvent;
use ambre_chrome::commands::{Key, KeyChar, ModifierKeys};
use ambre_draw::Consumed;

fn text(text: &str) -> InputEvent {
    InputEvent::Text {
        text: text.to_owned(),
    }
}

fn key(key: Key) -> InputEvent {
    InputEvent::Key {
        key,
        mods: ModifierKeys::NONE,
    }
}

/// What the held inputs write, with a mark for each key.
fn written(held: &[InputEvent]) -> String {
    held.iter()
        .map(|ev| match ev {
            InputEvent::Text { text } => text.as_str(),
            InputEvent::Key {
                key: Key::Enter, ..
            } => "<enter>",
            InputEvent::Key { .. } => "<back>",
            _ => "<other>",
        })
        .collect()
}

/// `CHROME-675`: a document that exists takes nothing typed while it opens,
/// and nothing comes back once it shows.
#[test]
fn an_open_document_drops_what_is_typed_under_its_loading_screen() {
    let mut gate = InputGate::default();
    assert!(
        gate.stop(&text("a")).is_none(),
        "an open gate stops nothing"
    );
    gate.close(Typed::Dropped);
    for ev in [text("a"), key(Key::Delete), key(Key::Enter)] {
        assert_eq!(gate.stop(&ev), Some(Consumed::No));
    }
    assert!(gate.open().is_none());
    assert!(gate.stop(&text("b")).is_none());
}

/// `CHROME-676`: a new document keeps its first letters, in order, and no
/// key that could reach past them. The list has an end.
#[test]
fn a_new_document_keeps_its_first_letters_in_order() {
    let mut gate = InputGate::default();
    gate.close(Typed::Kept);
    for ev in [
        key(Key::Char(KeyChar::A)),
        text("Ab"),
        key(Key::Backspace),
        key(Key::Delete),
        key(Key::Enter),
        InputEvent::CompositionEnd {
            text: "漢".to_owned(),
        },
    ] {
        assert!(gate.stop(&ev).is_some());
    }
    assert_eq!(
        written(&gate.open().expect("a new document")),
        "Ab<back><enter>漢"
    );

    gate.close(Typed::Kept);
    for _ in 0..HELD + 9 {
        assert_eq!(gate.stop(&text("x")), Some(Consumed::No));
    }
    assert_eq!(gate.open().map(|held| held.len()), Some(HELD));
}

/// `CHROME-677`: an open that failed drops the letters, and says once that
/// there were any.
#[test]
fn a_failed_open_tells_of_the_letters_it_drops() {
    let mut gate = InputGate::default();
    gate.close(Typed::Kept);
    assert_eq!(gate.give_up(), Held::None, "nothing was typed");
    gate.close(Typed::Kept);
    let _ = gate.stop(&text("a"));
    assert_eq!(gate.give_up(), Held::Some);
    assert_eq!(gate.give_up(), Held::None, "one notice");
    assert!(gate.is_closed());
    assert!(gate.open().is_none());
}

/// `CHROME-751`: a gate tells the letters it holds apart from an input it
/// only stops.
#[test]
fn a_gate_holds_letters_alone() {
    let mut gate = InputGate::default();
    gate.close(Typed::Dropped);
    let _ = gate.stop(&text("a"));
    assert_eq!(gate.letters(), Held::None, "dropped");
    gate.close(Typed::Kept);
    let _ = gate.stop(&key(Key::Escape));
    assert_eq!(gate.letters(), Held::None, "a key that writes nothing");
    let _ = gate.stop(&text("a"));
    assert_eq!(gate.letters(), Held::Some);
}
