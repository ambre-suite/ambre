use ambre_core::cell::CellVAlign;
use ambre_core::index::{Pos, Span};
use ambre_core::{Bounded, Char, FontWeight, OrderedStyle, Slant, TextAlign, Weight};
use kurbo::{Point, Size, Vec2};

use super::*;
use crate::logic::command::{DisplayNode, InitContent, ToileCommand};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::message::{DisplayElement, ListKind};

fn span(start: u32, end: u32) -> Span<Char> {
    Span::<Char>::new(Pos::new(start), Pos::new(end))
}

fn made(out: &ToileOutcome) -> Id<Element> {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("an element is made")
}

fn create(st: &mut ToileState, kind: ElementKind, body: impl Into<Body>) -> Id<Element> {
    made(&st.handle_command(ToileCommand::CreateElement {
        kind,
        at: Point::ZERO,
        size: Size::new(120.0, 80.0),
        content: InitContent::Text(body.into()),
        fill: None,
        correlate: None,
    }))
}

fn shown(st: &ToileState, id: &Id<Element>) -> DisplayElement {
    st.debug_viewport()
        .nodes
        .into_iter()
        .find_map(|n| match n {
            DisplayNode::Element(e) if &e.id == id => Some(e),
            _ => None,
        })
        .expect("the element is shown")
}

fn body(st: &ToileState, id: &Id<Element>) -> Body {
    shown(st, id).geom.body().cloned().expect("a body")
}

/// A second board that holds what `a` holds.
fn peer_of(a: &ToileState) -> ToileState {
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    b
}

/// Write on `st` the body `id` holds, changed by `change`, as an editor does.
fn edit(st: &mut ToileState, id: &Id<Element>, change: impl FnOnce(&mut Body)) -> ToileOutcome {
    let base = body(st, id);
    let mut text = base.clone();
    change(&mut text);
    st.handle_command(ToileCommand::SetText {
        id: id.clone(),
        base,
        text,
    })
}

fn bold(from: u32, to: u32) -> impl FnOnce(&mut Body) {
    move |body| {
        body.restyle(span(from, to), |look| look.weight = Some(Weight::Bold));
    }
}

fn format(st: &mut ToileState, id: &Id<Element>, edit: TextEdit) -> ToileOutcome {
    st.handle_command(ToileCommand::FormatText {
        ids: vec![id.clone()],
        edit,
    })
}

/// `TOILE-UI-065`: a word set bold reads back bold, and the display carries it
/// with the write.
#[test]
fn a_word_set_bold_shows_with_the_write_and_one_undo_takes_it_back() {
    let mut st = ToileState::new();
    let id = create(&mut st, ElementKind::Sticky, "one two");
    let out = edit(&mut st, &id, |body| {
        bold(4, 7)(body);
        body.splice(span(0, 3), "three", crate::message::RunLook::default());
    });
    assert!(out.update.is_some(), "a look is a change of the board");
    let held = body(&st, &id);
    assert_eq!(held.text(), "three two");
    assert_eq!(held.run_at(Pos::new(0)).0.weight, None);
    assert_eq!(held.run_at(Pos::new(6)).0.weight, Some(Weight::Bold));

    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        body(&st, &id),
        Body::from("one two"),
        "one gesture, one undo"
    );
    st.handle_command(ToileCommand::Redo);
    assert_eq!(body(&st, &id), held);
}

/// `TOILE-327`: a look, a letter, an alignment and a list written at once on
/// two peers all hold, and both read one body.
#[test]
fn two_peers_who_format_align_list_and_type_at_once_read_one_body() {
    let mut a = ToileState::new();
    let id = create(&mut a, ElementKind::Sticky, "one\ntwo\nthree");
    let mut b = peer_of(&a);

    let from_a = [
        edit(&mut a, &id, bold(0, 3)),
        edit(&mut a, &id, |body| {
            body.realign(span(4, 13), |look| {
                TextEdit::List(Some(ListKind::Bullet)).on_paragraph(look);
            });
        }),
    ];
    let from_b = [
        edit(&mut b, &id, |body| {
            body.splice(span(3, 3), " more", crate::message::RunLook::default());
        }),
        edit(&mut b, &id, |body| {
            body.realign(span(9, 9), |look| look.align = Some(TextAlign::Right));
        }),
    ];
    for out in &from_b {
        a.apply_remote(out.update.as_ref().expect("a delta"));
    }
    for out in &from_a {
        b.apply_remote(out.update.as_ref().expect("a delta"));
    }

    let held = body(&a, &id);
    assert_eq!(held, body(&b, &id));
    assert_eq!(held.text(), "one more\ntwo\nthree");
    assert_eq!(held.run_at(Pos::ZERO).0.weight, Some(Weight::Bold));
    let looks: Vec<_> = held
        .paragraphs()
        .map(|(_, _, look)| (look.align, look.list.map(|item| item.kind)))
        .collect();
    assert_eq!(
        looks,
        [
            (None, None),
            (Some(TextAlign::Right), Some(ListKind::Bullet)),
            (None, Some(ListKind::Bullet)),
        ]
    );
}

/// `TOILE-UI-502`: a change of a whole text takes the field off its runs, in
/// one undo, and leaves the other fields of the runs.
#[test]
fn a_change_of_a_whole_text_reaches_every_letter() {
    let mut st = ToileState::new();
    let id = create(&mut st, ElementKind::Sticky, "one two");
    edit(&mut st, &id, |body| {
        body.restyle(span(0, 3), |look| {
            look.weight = Some(Weight::Bold);
            look.slant = Some(Slant::Italic);
        });
    });
    let before = body(&st, &id);
    format(&mut st, &id, TextEdit::Weight(Weight::Regular));
    let run = body(&st, &id).run_at(Pos::ZERO).0;
    assert_eq!((run.weight, run.slant), (None, Some(Slant::Italic)));
    st.handle_command(ToileCommand::Undo);
    assert_eq!(body(&st, &id), before);

    format(&mut st, &id, TextEdit::Weight(Weight::Bold));
    let e = shown(&st, &id);
    assert_eq!(e.style.font.weight, Bounded::<FontWeight>::BOLD);
    assert_eq!(
        e.geom.body().map(|b| b.run_at(Pos::ZERO).0.weight),
        Some(None)
    );
}

/// `TOILE-UI-503`, `TOILE-UI-504`: a whole text takes an alignment and a
/// place, and a paragraph that had its own alignment follows.
#[test]
fn a_whole_text_takes_an_alignment_and_a_place() {
    let mut st = ToileState::new();
    let id = create(&mut st, ElementKind::Shape(ShapeKind::Rect), "one\ntwo");
    edit(&mut st, &id, |body| {
        body.realign(span(0, 0), |look| look.align = Some(TextAlign::Left));
    });
    format(&mut st, &id, TextEdit::Align(TextAlign::Right));
    format(&mut st, &id, TextEdit::Place(CellVAlign::Bottom));
    let e = shown(&st, &id);
    assert_eq!(e.style.align, Some(TextAlign::Right));
    assert_eq!(e.style.place, Some(CellVAlign::Bottom));
    assert!(e.geom.body().is_some_and(Body::is_plain));
}

/// `TOILE-UI-506`: a whole text becomes a list. Its level stops at the last
/// one, and a step out of the first leaves the list.
#[test]
fn a_whole_text_becomes_a_list_and_goes_in_and_out() {
    let mut st = ToileState::new();
    let id = create(&mut st, ElementKind::Text, "one\ntwo");
    let numbers = ListKind::Ordered(OrderedStyle::Decimal);
    format(&mut st, &id, TextEdit::List(Some(numbers)));
    let levels = |st: &ToileState| -> Vec<Option<u8>> {
        body(st, &id)
            .paragraphs()
            .map(|(_, _, look)| look.list.map(|item| item.level.get()))
            .collect()
    };
    assert_eq!(levels(&st), [Some(0), Some(0)]);
    for _ in 0..12 {
        format(
            &mut st,
            &id,
            TextEdit::Level(ambre_core::StepDirection::Forward),
        );
    }
    assert_eq!(levels(&st), [Some(8), Some(8)]);
    for _ in 0..9 {
        format(
            &mut st,
            &id,
            TextEdit::Level(ambre_core::StepDirection::Backward),
        );
    }
    assert_eq!(body(&st, &id), Body::from("one\ntwo"), "out of the list");
}

/// `TOILE-UI-505`: a duplicate and a paste keep every look, and a plain body
/// travels as an older client reads it.
#[test]
fn a_copy_keeps_the_looks_of_its_text() {
    let mut st = ToileState::new();
    let id = create(&mut st, ElementKind::Sticky, "one\ntwo");
    edit(&mut st, &id, |body| {
        bold(0, 2)(body);
        body.realign(span(4, 4), |look| look.align = Some(TextAlign::Center));
    });
    let held = body(&st, &id);
    let copy = made(&st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![id.clone()],
        delta: Vec2::new(10.0, 10.0),
    }));
    assert_eq!(body(&st, &copy), held);

    let payload = st
        .handle_command(ToileCommand::CopyElements {
            ids: vec![id.clone()],
            ticket: None,
        })
        .display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::Clipboard(_, payload) => Some(payload),
            _ => None,
        })
        .expect("a payload");
    let mut other = ToileState::new();
    let pasted = made(&other.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::ZERO,
    }));
    assert_eq!(body(&other, &pasted), held);
}

/// A locked element refuses a change of its look, as every other edit.
#[test]
fn a_locked_text_keeps_its_look() {
    let mut st = ToileState::new();
    let id = create(&mut st, ElementKind::Sticky, "one");
    st.handle_command(ToileCommand::LockElements {
        ids: vec![id.clone()],
        lock: crate::message::LockState::Locked,
    });
    let out = format(&mut st, &id, TextEdit::Weight(Weight::Bold));
    assert!(out.update.is_none());
}

/// `TOILE-328`: a look sits on letters, so the last paragraph keeps none while
/// it holds no letter. The write reads back as the body the view echoes.
#[test]
fn an_empty_last_paragraph_keeps_no_look() {
    let mut st = ToileState::new();
    let id = create(&mut st, ElementKind::Sticky, "one\n");
    edit(&mut st, &id, |body| {
        body.realign(span(0, 4), |look| look.align = Some(TextAlign::Center));
        body.realign(span(4, 4), |look| look.align = Some(TextAlign::Center));
    });
    let looks: Vec<_> = body(&st, &id)
        .paragraphs()
        .map(|(_, _, look)| look.align)
        .collect();
    assert_eq!(looks, [Some(TextAlign::Center), None]);
}

/// `TOILE-UI-508`: a change of a look writes no letter, and reaches no other
/// element.
#[test]
fn a_change_of_a_look_touches_no_letter_and_no_other_text() {
    let mut st = ToileState::new();
    let one = create(&mut st, ElementKind::Sticky, "one");
    let two = create(&mut st, ElementKind::Sticky, "two");
    let before = shown(&st, &two);
    format(&mut st, &one, TextEdit::Weight(Weight::Bold));
    edit(&mut st, &one, bold(0, 2));
    assert_eq!(body(&st, &one).text(), "one");
    let after = shown(&st, &two);
    assert_eq!(after.style, before.style);
    assert_eq!(body(&st, &two), Body::from("two"));
}
