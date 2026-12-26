//! An embed under the pointer and the keyboard, driven through the view.

use super::*;
use crate::message::{DisplayGeom, InputFocus, LockState};

/// Over the right part of [`A`].
const OVER: Rect = Rect::new(100.0, 0.0, 250.0, 120.0);

/// The nested document `id`.
fn nested(id: &str, bounds: Rect) -> DisplayElement {
    let mut element = sticky(id, bounds);
    element.kind = ElementKind::DocEmbed;
    element.geom = DisplayGeom::DocEmbed {
        document_id: Id::<Document>::mint(),
        doc_type: ambre_core::DocType::Trame,
        focused: InputFocus::Board,
    };
    element
}

/// The web page `id`.
fn web(id: &str, bounds: Rect) -> DisplayElement {
    let mut element = sticky(id, bounds);
    element.kind = ElementKind::Embed;
    element.geom = DisplayGeom::Embed(None);
    element
}

/// A board that holds `elements`, the backmost first.
fn board(elements: Vec<DisplayElement>) -> Rig {
    let mut rig = Rig::new();
    rig.show(elements.into_iter().map(DisplayNode::Element).collect());
    rig.sent();
    rig
}

/// The embed that holds the input, a nested document or a web page.
fn entered(rig: &Rig) -> Option<Id<Element>> {
    rig.view.embed_focus.current().cloned()
}

/// Whether the child took the last event of the view.
fn routed(rig: &Rig) -> bool {
    rig.view.child_route().is_some()
}

/// The commands that change the board.
fn writes(rig: &mut Rig) -> Vec<ToileCommand> {
    let mut sent = rig.sent();
    sent.retain(|c| {
        matches!(
            c,
            ToileCommand::MoveElements { .. } | ToileCommand::DeleteElements { .. }
        )
    });
    sent
}

/// `TOILE-UI-091`, `TOILE-UI-321`, `TOILE-UI-322`, `TOILE-UI-330`: a click
/// enters the topmost embed under it and stays with the board. The next press
/// goes to the child. A click beside the embed leaves it, and a web page is
/// entered as a nested document is.
#[test]
fn a_click_enters_the_topmost_embed_and_a_click_beside_leaves_it() {
    let mut rig = board(vec![
        nested("under", A),
        nested("over", OVER),
        web("web", B),
    ]);
    let shared = rig.screen(150.0, 50.0);
    rig.press(shared);
    assert!(!routed(&rig), "the press that enters is the board's");
    rig.release(shared);
    assert!(!routed(&rig), "and so is its release");
    assert_eq!(entered(&rig), Some(eid("over")));

    rig.press(shared);
    assert!(routed(&rig), "a press inside is the child's");
    rig.release(shared);
    assert_eq!(entered(&rig), Some(eid("over")), "a click inside keeps it");

    rig.click(900.0, 600.0);
    assert_eq!(entered(&rig), None);
    rig.click(400.0, 50.0);
    assert_eq!(entered(&rig), Some(eid("web")));
}

/// `TOILE-UI-015`: a press inside the entered embed reaches the child in its
/// own pixels. The child starts at the corner of the embed, and one of its
/// pixels is one of the screen, whatever the zoom.
#[test]
fn a_press_inside_reaches_the_child_in_its_own_pixels() {
    let mut rig = board(vec![nested("b", B)]);
    rig.view.cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.0);
    let at = rig.screen(B.x0 + 30.0, B.y0 + 20.0);
    rig.click(B.x0 + 30.0, B.y0 + 20.0);
    rig.press(at);
    assert_eq!(rig.view.child_route(), Some(eid("b")));
    let child = rig.view.embed_to_child_space(at.into()).unwrap();
    assert!(
        (child - kurbo::Point::new(60.0, 40.0)).hypot() < 1e-6,
        "{child}"
    );
}

/// `TOILE-UI-324`, `TOILE-UI-325`: a drag moves the embed and enters nothing.
/// A drag of another embed leaves the entered one as it is.
#[test]
fn a_drag_moves_an_embed_and_changes_no_focus() {
    let mut rig = board(vec![nested("a", A), web("b", B)]);
    drag(&mut rig, (400.0, 50.0), (440.0, 90.0));
    assert_eq!(entered(&rig), None);
    assert_eq!(writes(&mut rig).len(), 1, "the board moves the page");

    rig.click(50.0, 50.0);
    assert_eq!(entered(&rig), Some(eid("a")));
    drag(&mut rig, (400.0, 50.0), (440.0, 90.0));
    assert_eq!(entered(&rig), Some(eid("a")));
    assert_eq!(writes(&mut rig).len(), 1);
}

/// `TOILE-UI-092`: a click on a locked embed enters nothing, and it enters the
/// live embed under the locked one.
#[test]
fn a_locked_embed_is_not_entered_and_hides_none() {
    let mut over = nested("over", OVER);
    over.locked = LockState::Locked;
    let mut rig = board(vec![nested("under", A), over]);
    rig.click(220.0, 50.0);
    assert_eq!(entered(&rig), None, "the locked embed alone");
    rig.click(150.0, 50.0);
    assert_eq!(entered(&rig), Some(eid("under")));
}

/// `TOILE-UI-326`, `TOILE-UI-329`, `TOILE-UI-093`: the entered child gets a
/// key, a letter, a composition and a wheel over the embed, and the board acts
/// on none. A wheel beside it pans the board. `Escape` gives the keys back, so
/// `Delete` then removes the embed.
#[test]
fn the_keys_are_the_childs_until_escape() {
    let mut rig = board(vec![nested("a", A)]);
    rig.click(50.0, 50.0);
    rig.sent();
    let camera = rig.view.cam.center;
    let none = ModifierKeys::NONE;
    let typed = |text: &str| text.to_owned();
    for (said, ev) in [
        (
            "Delete",
            InputEvent::Key {
                key: Key::Delete,
                mods: none,
            },
        ),
        (
            "a tool key",
            InputEvent::Key {
                key: Key::Char(KeyChar::R),
                mods: none,
            },
        ),
        ("a letter", InputEvent::Text { text: typed("r") }),
        (
            "a preview",
            InputEvent::CompositionUpdate { text: typed("e") },
        ),
        (
            "a composition",
            InputEvent::CompositionEnd { text: typed("e") },
        ),
    ] {
        rig.input(ev);
        assert!(routed(&rig), "{said}");
    }
    wheel(&mut rig, (0.0, 30.0), 0, none);
    assert!(routed(&rig), "a wheel over the embed");
    assert_eq!(rig.view.cam.center, camera);
    assert!(writes(&mut rig).is_empty());

    let beside = rig.screen(900.0, 300.0);
    rig.input(InputEvent::PointerMove {
        at: pointer(beside.0, beside.1),
    });
    wheel(&mut rig, (4.0, 30.0), 0, none);
    assert!(!routed(&rig), "a wheel beside it");
    assert_ne!(rig.view.cam.center, camera);
    assert_eq!(entered(&rig), Some(eid("a")), "a pan leaves the focus");

    rig.key(Key::Escape, none);
    assert!(!routed(&rig));
    assert_eq!(entered(&rig), None);
    rig.key(Key::Delete, none);
    assert!(
        matches!(&writes(&mut rig)[..], [ToileCommand::DeleteElements { .. }]),
        "the embed is still selected, and the board has the keys"
    );
}
