use super::send_faces;
use crate::host::children::{Pointed, leave_child, paint_children, reconcile_children, remap_with};
use ambre_bus::DocType;
use ambre_canvas::InputEvent;
use ambre_chrome::commands::{Key, KeyChar, ModifierKeys};
use ambre_core::id::{Document, Element, Id};
use ambre_draw::testing::{DrawOp, RecordingSurface};
use ambre_draw::{Affine, Color, DrawSurface, Point, Rect, Size};
use ambre_logic::app::LogicCommand;
use ambre_toile::ui::embed::VisibleEmbed;
use std::collections::HashMap;
use wasm_bindgen_test::wasm_bindgen_test;

fn embed(element: &str, document_id: Id<Document>, to_screen: Affine) -> VisibleEmbed {
    VisibleEmbed {
        element: Id::<Element>::from_text(element.to_owned()),
        document_id,
        doc_type: DocType::Trame,
        screen_rect: Rect::new(10.0, 20.0, 110.0, 80.0),
        child_size: Size::new(100.0, 60.0),
        to_screen,
        focused: ambre_toile::message::InputFocus::Board,
    }
}

fn pointers() -> Vec<InputEvent> {
    vec![
        InputEvent::PointerDown {
            at: pointer(5.0, 6.0),
            button: ambre_canvas::PointerButton::Primary,
            mods: ModifierKeys::NONE,
        },
        InputEvent::PointerMove {
            at: pointer(5.0, 6.0),
        },
        InputEvent::PointerUp {
            at: pointer(5.0, 6.0),
            button: ambre_canvas::PointerButton::Primary,
            mods: ModifierKeys::NONE,
        },
        InputEvent::DoubleClick {
            at: pointer(5.0, 6.0),
        },
    ]
}

/// A pointer at canvas `(x, y)`, as the host hands it over.
fn pointer(x: f64, y: f64) -> ambre_core::Point<ambre_core::Px<ambre_core::View>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(x as f32),
        ambre_core::Px::<ambre_core::View>::new(y as f32),
    )
}

/// `TOILE-UI-328`: a pointer event the board cannot map into the child is
/// dropped. It is never handed over with the board's own coordinate.
#[wasm_bindgen_test]
fn an_unmappable_pointer_event_is_dropped() {
    for ev in pointers() {
        assert!(
            remap_with(&ev, |_| None).is_none(),
            "an unmapped pointer reached the child"
        );
    }
    // And a mappable one arrives in the child's space.
    let moved = remap_with(
        &InputEvent::PointerMove {
            at: pointer(5.0, 6.0),
        },
        |p| Some(Point::new(p.x - 5.0, p.y - 6.0)),
    );
    assert!(matches!(moved, Some(InputEvent::PointerMove { at }) if at == pointer(0.0, 0.0)));
}

/// A key, a character, a composition step and a wheel reach
/// the child as they came. They carry no position, so even a board that
/// cannot map a point hands them over unchanged.
#[wasm_bindgen_test]
fn a_key_a_character_a_composition_and_a_wheel_reach_the_child_verbatim() {
    let key = InputEvent::Key {
        key: Key::Char(KeyChar::A),
        mods: ModifierKeys::PRIMARY_SHIFT,
    };
    assert!(matches!(
        remap_with(&key, |_| None),
        Some(InputEvent::Key {
            key: Key::Char(KeyChar::A),
            mods: ModifierKeys::PRIMARY_SHIFT
        })
    ));
    let text = InputEvent::Text {
        text: "é".to_owned(),
    };
    assert!(matches!(remap_with(&text, |_| None), Some(InputEvent::Text { text }) if text == "é"));
    let step = InputEvent::CompositionUpdate {
        text: "かな".to_owned(),
    };
    assert!(matches!(
        remap_with(&step, |_| None),
        Some(InputEvent::CompositionUpdate { text }) if text == "かな"
    ));
    let end = InputEvent::CompositionEnd {
        text: "仮名".to_owned(),
    };
    assert!(matches!(
        remap_with(&end, |_| None),
        Some(InputEvent::CompositionEnd { text }) if text == "仮名"
    ));
    let delta = ambre_canvas::WheelDelta::new(
        ambre_core::Vector::new(
            ambre_canvas::WheelAmount::new(1.5),
            ambre_canvas::WheelAmount::new(-3.0),
        ),
        ambre_canvas::WheelDeltaMode::Line,
    );
    let pinch = ambre_chrome::commands::ModifierKeys::PRIMARY;
    let wheel = InputEvent::Wheel { delta, mods: pinch };
    assert!(matches!(
        remap_with(&wheel, |_| None),
        Some(InputEvent::Wheel { delta: kept, mods }) if kept == delta && mods == pinch
    ));
}

/// `TOILE-UI-097`: two embeds of one document are two children, each made
/// for its own element, and a third reconcile keeps them both.
#[wasm_bindgen_test]
fn two_embeds_of_one_document_are_two_children() {
    let doc = Id::<Document>::mint();
    let embeds = [
        embed("a", doc, Affine::IDENTITY),
        embed("b", doc, Affine::IDENTITY),
    ];
    let mut children: HashMap<Id<Element>, String> = HashMap::new();
    let mut sizes = HashMap::new();
    let mut made = Vec::new();
    reconcile_children(
        &mut children,
        &mut sizes,
        &embeds,
        |e| {
            made.push(e.element.as_str().to_owned());
            e.element.as_str().to_owned()
        },
        |_, _| {},
        |_| false,
    );
    assert_eq!(children.len(), 2, "two embeds of one document share a view");
    assert_eq!(made, ["a", "b"]);
    assert_eq!(children[&Id::<Element>::from_text("b".to_owned())], "b");
}

/// A child that changed on its own makes the board
/// recomposite, and a quiet frame does not.
#[wasm_bindgen_test]
fn a_child_that_changed_on_its_own_repaints_the_board() {
    let embeds = [embed("a", Id::<Document>::mint(), Affine::IDENTITY)];
    let mut children: HashMap<Id<Element>, u32> = HashMap::new();
    let mut sizes = HashMap::new();
    let mut pass = |changed: bool| {
        reconcile_children(
            &mut children,
            &mut sizes,
            &embeds,
            |_| 0,
            |_, _| {},
            |_| changed,
        )
    };
    assert!(pass(false), "a fresh child does not repaint the board");
    assert!(!pass(false), "a quiet frame repaints the board");
    assert!(
        pass(true),
        "a child's own change does not repaint the board"
    );
}

/// `TOILE-UI-096`, `TOILE-UI-320`: a child paints inside its embed's clip,
/// through the embed's own transform, and both are popped after it. The
/// content and the overlay pass both go through this one walk, so a
/// rotated embed paints both halves of its child rotated.
#[wasm_bindgen_test]
fn a_child_paints_inside_its_embeds_clip_and_transform() {
    let turned = Affine::translate((40.0, 30.0)) * Affine::rotate(0.5);
    let embeds = [embed("a", Id::<Document>::mint(), turned)];
    let mut children: HashMap<Id<Element>, ()> =
        HashMap::from([(Id::<Element>::from_text("a".to_owned()), ())]);
    let mut surface = RecordingSurface::new();
    let red = Color::from_rgba8(255, 0, 0, 255);
    paint_children(&mut surface, &embeds, &mut children, |_, s| {
        s.fill_rect(Rect::new(0.0, 0.0, 4.0, 4.0), red);
    });
    assert_eq!(
        surface.ops(),
        [
            DrawOp::PushClip {
                rect: embeds[0].screen_rect
            },
            DrawOp::PushTransform { transform: turned },
            DrawOp::FillRect {
                rect: Rect::new(0.0, 0.0, 4.0, 4.0),
                color: red
            },
            DrawOp::PopTransform,
            DrawOp::PopClip,
        ]
    );
    assert!(surface.clips_balanced() && surface.transforms_balanced());
}

/// `CANVAS-068`: a face fetched after boot reaches the Logic thread as the
/// load a base face is, with its bytes intact. A full channel holds it
/// rather than wait, and the relay's flush sends it.
#[wasm_bindgen_test]
fn a_late_face_reaches_the_logic_thread_as_a_base_face_does() {
    let (tx, from_ui) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<1>());
    let to_logic = crate::outbox::ShellOutbox::new(tx);
    let face = |bytes: Vec<u8>| vec![ambre_core::Payload::<ambre_core::FontBytes>::new(bytes)];
    assert_eq!(
        send_faces(&to_logic, face(vec![1, 2, 3])),
        ambre_bus::SendOutcome::Sent
    );
    assert_eq!(
        send_faces(&to_logic, face(vec![4])),
        ambre_bus::SendOutcome::Held
    );
    match from_ui.try_recv() {
        Ok(LogicCommand::LoadFonts { faces }) => assert_eq!(faces, [vec![1, 2, 3]]),
        other => panic!("not a font load: {other:?}"),
    }
    assert_eq!(to_logic.flush(), ambre_bus::SendOutcome::Sent);
    match from_ui.try_recv() {
        Ok(LogicCommand::LoadFonts { faces }) => assert_eq!(faces, [vec![4]]),
        other => panic!("the held face did not arrive: {other:?}"),
    }
}

/// `CHROME-675`, `CHROME-677`: a page whose document opens hands no input to
/// its view. A new document that fails to open drops its letters with a
/// notice, once.
#[wasm_bindgen_test]
fn a_page_that_opens_hands_no_input_to_its_view() {
    use crate::input_gate::Typed;
    let notices = ambre_canvas::NoticePublisher::new();
    let mut host = super::super::cell::tests::frame_host(notices.clone());
    let letter = InputEvent::Text {
        text: "a".to_owned(),
    };
    host.close_input(Typed::Dropped);
    for ev in pointers().iter().chain([&letter]) {
        assert!(!host.handle_input(ev).is_yes());
    }
    host.drop_input();
    assert!(
        notices.take().is_empty(),
        "nothing was kept, so none is lost"
    );

    host.close_input(Typed::Kept);
    let _ = host.handle_input(&letter);
    host.drop_input();
    host.drop_input();
    assert_eq!(notices.take().len(), 1, "the user is told once");
    assert!(host.gate.is_closed(), "the page shows no document");

    host.close_input(Typed::Kept);
    let _ = host.handle_input(&letter);
    host.close_input(Typed::Dropped);
    assert_eq!(notices.take().len(), 1, "left before it opened");
}

/// `CANVAS-120`: a child hears once that the pointer left it, for the board or
/// for another child, and hears nothing while it keeps the pointer.
#[wasm_bindgen_test]
fn a_child_hears_that_the_pointer_left_it() {
    #[derive(Default)]
    struct Heard(usize);
    impl Pointed for Heard {
        fn hear(&mut self, ev: &InputEvent) {
            assert!(matches!(ev, InputEvent::PointerLeave));
            self.0 += 1;
        }
    }
    let [a, b] = ["a", "b"].map(|id| Id::<Element>::from_text(id.to_owned()));
    let mut children = HashMap::from([(a.clone(), Heard(0)), (b.clone(), Heard(0))]);
    let mut pointed = None;
    let to = InputEvent::PointerMove {
        at: pointer(1.0, 1.0),
    };
    let key = InputEvent::KeyUp { key: Key::Escape };
    let route = [
        (Some(&a), &to),
        (Some(&a), &to),
        (None, &key),
        (Some(&b), &to),
        (None, &to),
        (None, &to),
    ];
    for (route, ev) in route {
        leave_child(&mut children, &mut pointed, route, ev);
    }
    assert_eq!((children[&a].0, children[&b].0), (1, 1));
}
