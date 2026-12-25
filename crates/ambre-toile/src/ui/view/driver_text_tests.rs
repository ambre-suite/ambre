//! The formatting of a text under edit, driven through the view.

use super::*;
use crate::message::{Body, DisplayGeom, ListKind, TextEdit};
use ambre_core::index::{Pos, Span};
use ambre_core::{Char, OrderedStyle, TextAlign, Weight};

/// The body a bold middle and a right-aligned list give.
fn dressed() -> Body {
    let letters = |from, to| Span::new(Pos::<Char>::from_usize(from), Pos::<Char>::from_usize(to));
    let mut body = Body::from("one two\nmilk");
    body.restyle(letters(4, 7), |look| {
        look.weight = Some(Weight::Bold);
        look.ink = Some(Rgba::from_channels(200, 0, 0, 255));
    });
    body.realign(letters(0, 0), |look| look.align = Some(TextAlign::Right));
    body.realign(letters(8, 8), |look| {
        TextEdit::List(Some(ListKind::Ordered(OrderedStyle::Decimal))).on_paragraph(look);
    });
    body
}

/// A rig that shows one shape holding `body`, with its editor open.
fn editing_rig(body: Body) -> Rig {
    let mut rig = Rig::new();
    let mut shape = labelled("r", A, "");
    shape.geom = DisplayGeom::Rect(body);
    rig.show(vec![DisplayNode::Element(shape)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.paint();
    rig.sent();
    rig
}

/// What the close writes as the new body.
fn closed(rig: &mut Rig) -> Option<Body> {
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    rig.sent().into_iter().find_map(|command| match command {
        ToileCommand::SetText { text, .. } => Some(text),
        _ => None,
    })
}

/// `TOILE-UI-501`: a text with looks, an alignment and a list is drawn under
/// edit where the board draws it, markers included.
#[test]
fn a_dressed_body_does_not_move_when_its_editor_opens() {
    let mut rig = Rig::new();
    let mut shape = labelled("r", A, "");
    shape.geom = DisplayGeom::Rect(dressed());
    rig.show(vec![DisplayNode::Element(shape)]);
    let mut committed = glyph_runs(&rig.paint());
    assert!(
        committed.len() >= 4,
        "three runs and a marker: {committed:?}"
    );
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    assert_eq!(editing(&rig), Some(eid("r")));
    let mut edited = glyph_runs(&rig.paint());
    assert_eq!(edited.len(), committed.len());
    committed.sort_unstable();
    edited.sort_unstable();
    for (e, c) in edited.iter().zip(&committed) {
        assert!(
            e.iter().zip(c).all(|(a, b)| (a - b).abs() <= 500),
            "a run moved under edit: {e:?} against {c:?}"
        );
    }
}

/// `TOILE-UI-065`: a chord on a selection dresses that selection alone, and
/// the close writes it. An editor closed with no change writes nothing.
#[test]
fn a_chord_makes_the_selected_letters_bold() {
    let mut rig = editing_rig("one two".into());
    rig.key(Key::End, ModifierKeys::NONE);
    for _ in 0..3 {
        rig.key(Key::ArrowLeft, ModifierKeys::SHIFT);
    }
    assert!(rig.key(Key::Char(KeyChar::B), ModifierKeys::PRIMARY));
    rig.paint();
    let body = closed(&mut rig).expect("a change of look is a change");
    let bold: Vec<_> = body
        .runs()
        .map(|(span, look)| (span.start.to_usize(), span.end.to_usize(), look.weight))
        .collect();
    assert_eq!(bold, [(4, 7, Some(Weight::Bold))]);
    assert_eq!(closed(&mut editing_rig(body)), None);
}

/// The chord again takes the look off, and a chord with nothing selected
/// dresses what is typed next.
#[test]
fn a_chord_is_a_switch() {
    let mut rig = editing_rig("one".into());
    for _ in 0..2 {
        rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
        rig.key(Key::Char(KeyChar::I), ModifierKeys::PRIMARY);
        rig.paint();
    }
    rig.key(Key::End, ModifierKeys::NONE);
    rig.key(Key::Char(KeyChar::U), ModifierKeys::PRIMARY);
    rig.type_text("!");
    rig.paint();
    let body = closed(&mut rig).expect("a letter came");
    let runs: Vec<_> = body.runs().map(|(span, _)| span.start.to_usize()).collect();
    assert_eq!((body.text(), runs.as_slice()), ("one!", [3].as_slice()));
}

/// `TOILE-UI-507`: a marker typed at the start of a text makes a list, and
/// `Tab` moves the level. `Enter` goes on with the list, and `Enter` again on
/// the empty item steps out of it.
#[test]
fn a_list_is_typed_from_the_keyboard() {
    let mut rig = editing_rig(Body::default());
    rig.type_text("-");
    rig.type_text(" ");
    rig.type_text("milk");
    rig.paint();
    assert!(rig.key(Key::Tab, ModifierKeys::NONE));
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.type_text("eggs");
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.type_text("done");
    rig.paint();
    let body = closed(&mut rig).expect("a text came");
    let read: Vec<_> = body
        .paragraphs()
        .map(|(_, text, look)| (text, look.list.map(|item| item.level.get())))
        .collect();
    assert_eq!(read, [("milk", Some(1)), ("eggs", Some(1)), ("done", None)]);
}

/// `Tab` outside a list is left to the page.
#[test]
fn tab_outside_a_list_is_not_taken() {
    let mut rig = editing_rig("one".into());
    assert!(!rig.key(Key::Tab, ModifierKeys::NONE));
    let mut rig = editing_rig(dressed());
    assert!(rig.key(Key::Tab, ModifierKeys::SHIFT));
    rig.paint();
    let body = closed(&mut rig).expect("the item left its list");
    assert!(body.paragraphs().all(|(_, _, look)| look.list.is_none()));
}
