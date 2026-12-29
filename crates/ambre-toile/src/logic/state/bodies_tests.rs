use ambre_core::cell::CellVAlign;
use ambre_core::index::{Pos, Span};
use ambre_core::{Bounded, Char, FontWeight, OrderedStyle, Slant, TextAlign, Weight};
use kurbo::{Point, Size, Vec2};

use super::*;
use crate::logic::command::{DisplayNode, InitContent, ToileCommand};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::message::{DisplayElement, ListKind, RunLook};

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

/// The body both peers read once each changed `start` before it saw the
/// other's change.
fn at_once(
    start: impl Into<Body>,
    on_a: impl FnOnce(&mut ToileState, &Id<Element>) -> ToileOutcome,
    on_b: impl FnOnce(&mut ToileState, &Id<Element>) -> ToileOutcome,
) -> DisplayElement {
    let mut a = ToileState::new();
    let id = create(&mut a, ElementKind::Sticky, start);
    let mut b = peer_of(&a);
    let from_a = on_a(&mut a, &id);
    let from_b = on_b(&mut b, &id);
    a.apply_remote(from_b.update.as_ref().expect("a delta of b"));
    b.apply_remote(from_a.update.as_ref().expect("a delta of a"));
    let held = shown(&a, &id);
    let other = shown(&b, &id);
    assert_eq!(held.geom.body(), other.geom.body(), "one text on both");
    assert_eq!(held.style, other.style, "one style on both");
    held
}

/// The change of the paragraph at `at`.
fn paragraph(at: u32, change: TextEdit) -> impl FnOnce(&mut Body) {
    move |body| body.realign(span(at, at), |look| change.on_paragraph(look))
}

fn letters(at: (u32, u32), put: &'static str) -> impl FnOnce(&mut Body) {
    move |body| body.splice(span(at.0, at.1), put, crate::message::RunLook::default())
}

fn looks(element: &DisplayElement) -> Vec<(Option<TextAlign>, Option<ListKind>)> {
    let body = element.geom.body().expect("a body");
    body.paragraphs()
        .map(|(_, _, look)| (look.align, look.list.map(|item| item.kind)))
        .collect()
}

/// `TOILE-327`: two peers set two alignments, or two lists, on one paragraph.
/// One of the two holds over the whole paragraph, the same on both.
#[test]
fn two_looks_of_one_paragraph_set_at_once_leave_one_of_them() {
    let (left, right) = (TextAlign::Center, TextAlign::Right);
    let held = at_once(
        "one two",
        |a, id| edit(a, id, paragraph(0, TextEdit::Align(left))),
        |b, id| edit(b, id, paragraph(0, TextEdit::Align(right))),
    );
    let [(Some(align), None)] = looks(&held)[..] else {
        panic!("one alignment: {:?}", looks(&held));
    };
    assert!([left, right].contains(&align));

    let kinds = [ListKind::Bullet, ListKind::Ordered(OrderedStyle::Decimal)];
    let held = at_once(
        "one two",
        |a, id| edit(a, id, paragraph(0, TextEdit::List(Some(kinds[0])))),
        |b, id| edit(b, id, paragraph(0, TextEdit::List(Some(kinds[1])))),
    );
    let [(None, Some(kind))] = looks(&held)[..] else {
        panic!("one list: {:?}", looks(&held));
    };
    assert!(kinds.contains(&kind));
}

/// `TOILE-327`: one peer centres a paragraph. The other splits it, joins it
/// to the one before, or deletes its first letter. Every letter stays, and so
/// does the centre where that paragraph still opens.
#[test]
fn a_paragraph_cut_or_joined_while_a_peer_formats_it_reads_the_same_on_both() {
    let centre = |at| paragraph(at, TextEdit::Align(TextAlign::Center));
    type Case = (
        u32,
        (u32, u32),
        &'static str,
        &'static str,
        &'static [Option<TextAlign>],
    );
    let cases: [Case; 4] = [
        // The text is "one\ntwo six".
        (
            4,
            (7, 8),
            "\n",
            "one\ntwo\nsix",
            &[None, Some(TextAlign::Center), Some(TextAlign::Center)],
        ),
        (4, (3, 4), " ", "one two six", &[None]),
        (0, (3, 4), " ", "one two six", &[Some(TextAlign::Center)]),
        (
            4,
            (4, 5),
            "",
            "one\nwo six",
            &[None, Some(TextAlign::Center)],
        ),
    ];
    for (at, cut, put, text, aligns) in cases {
        let held = at_once(
            "one\ntwo six",
            |a, id| edit(a, id, centre(at)),
            |b, id| edit(b, id, letters(cut, put)),
        );
        assert_eq!(held.geom.body().expect("a body").text(), text);
        let read: Vec<_> = looks(&held).into_iter().map(|(align, _)| align).collect();
        assert_eq!(read, aligns, "{text:?}");
    }
}

/// `TOILE-UI-502`: a peer types and formats a run while the whole text is
/// made bold. The whole takes the style of the element, the letters typed
/// take it too, and the run keeps the look the peer gave it.
#[test]
fn a_run_formatted_while_the_whole_text_is_keeps_its_own_look() {
    let held = at_once(
        "one two",
        |a, id| format(a, id, TextEdit::Weight(Weight::Bold)),
        |b, id| {
            edit(b, id, |body| {
                body.restyle(span(4, 7), |look| look.weight = Some(Weight::Regular));
                letters((7, 7), " six")(body);
            })
        },
    );
    assert!(held.style.font.weight.is_bold());
    let body = held.geom.body().expect("a body");
    assert_eq!(body.text(), "one two six");
    let weights = [0, 4, 8].map(|at| body.run_at(Pos::new(at)).0.weight);
    assert_eq!(weights, [None, Some(Weight::Regular), None]);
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
    let held = body(&st, &id);
    let run = held.run_at(Pos::ZERO).0;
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

/// `TOILE-UI-589`: a look given to a group reaches each unlocked text inside,
/// at any depth, as one undo item. Two groups a peer wrote into each other end.
#[test]
fn a_change_of_a_group_reaches_each_text_inside() {
    let mut st = ToileState::new();
    let ids = [0; 4].map(|_| create(&mut st, ElementKind::Sticky, "word"));
    let [a, b, held, out] = &ids;
    let mut bind = |members: &[&Id<Element>]| {
        st.handle_command(ToileCommand::GroupElements {
            ids: members.iter().map(|id| (*id).clone()).collect(),
        });
        st.enclosing_group(members[0]).expect("a group")
    };
    let inner = bind(&[a, held]);
    let outer = bind(&[&inner, b]);
    st.handle_command(ToileCommand::LockElements {
        ids: vec![held.clone()],
        lock: crate::message::LockState::Locked,
    });
    let bold = |st: &ToileState| {
        ids.each_ref()
            .map(|id| shown(st, id).style.font.weight == Bounded::<FontWeight>::BOLD)
    };
    format(&mut st, &outer, TextEdit::Weight(Weight::Bold));
    assert_eq!(bold(&st), [true, true, false, false], "{out:?} is outside");
    st.handle_command(ToileCommand::Undo);
    assert_eq!(bold(&st), [false; 4]);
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

/// `TOILE-390`: the list picked on a shape with no letter stays, for a peer
/// and for a copy too. The letters typed next are its item, and a second press
/// takes the list off.
#[test]
fn a_text_with_no_letter_keeps_its_list() {
    let list = |st: &ToileState, id: &Id<Element>| {
        let body = body(st, id);
        let kinds = body
            .paragraphs()
            .map(|(_, _, look)| look.list.map(|item| item.kind));
        kinds.collect::<Vec<_>>()
    };
    let item = ListKind::Bullet;
    let kind = ElementKind::Shape(ShapeKind::Rect);
    for kind in [kind, ElementKind::Sticky, ElementKind::Text] {
        let mut st = ToileState::new();
        let id = create(&mut st, kind, "");
        let press = |st: &mut ToileState| {
            st.handle_command(ToileCommand::SwitchText {
                ids: vec![id.clone()],
                edit: TextEdit::List(Some(ListKind::Bullet)),
            });
        };
        press(&mut st);
        assert_eq!(list(&st, &id), [Some(item)], "{kind:?}");
        assert_eq!(list(&peer_of(&st), &id), [Some(item)]);
        let copy = made(&st.handle_command(ToileCommand::DuplicateElements {
            ids: vec![id.clone()],
            delta: Vec2::new(10.0, 10.0),
        }));
        assert_eq!(list(&st, &copy), [Some(item)], "a copy");
        press(&mut st);
        assert_eq!(list(&st, &id), [None], "a second press");
        st.handle_command(ToileCommand::Undo);
        assert_eq!(list(&st, &id), [Some(item)]);
        edit(&mut st, &id, |body| {
            body.splice(span(0, 0), "one", RunLook::default());
        });
        assert_eq!(list(&st, &id), [Some(item)], "the letters are the item");
        press(&mut st);
        edit(&mut st, &id, |body| {
            body.splice(span(0, 3), "", RunLook::default());
        });
        assert_eq!(list(&st, &id), [None], "no list comes back");
    }
}

/// A text whose bold letters all went reads plain. What is typed there next
/// is plain too, and both peers read it so (`TOILE-327`).
#[test]
fn letters_typed_where_bold_ones_went_stay_plain() {
    for (gone, at) in [(span(0, 4), 0), (span(3, 8), 3), (span(0, 9), 0)] {
        let mut a = ToileState::new();
        let id = create(&mut a, ElementKind::Sticky, "one\ntwo x");
        edit(&mut a, &id, |body| {
            body.restyle(gone, |look| look.weight = Some(Weight::Bold));
            body.realign(gone, |look| look.align = Some(TextAlign::Right));
        });
        edit(&mut a, &id, |body| {
            body.splice(gone, "", RunLook::default())
        });
        edit(&mut a, &id, |body| {
            body.realign(span(0, 0), |look| *look = Default::default());
        });
        let left = body(&a, &id);
        assert!(left.is_plain(), "{gone:?}");
        edit(&mut a, &id, |body| {
            body.splice(span(at, at), "new", RunLook::default());
        });
        assert!(body(&a, &id).is_plain(), "{gone:?}");
        assert_eq!(body(&peer_of(&a), &id), body(&a, &id));
    }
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

/// `TOILE-UI-608`: a switch reads the texts it can write. A locked note that
/// is not bold holds no press back, and letters in bold count as the note.
#[test]
fn a_switch_reads_the_texts_it_can_write() {
    let mut st = ToileState::new();
    let [free, lettered, locked] =
        ["one", "two", "three"].map(|text| create(&mut st, ElementKind::Sticky, text));
    format(&mut st, &free, TextEdit::Weight(Weight::Bold));
    edit(&mut st, &lettered, bold(0, 3));
    st.handle_command(ToileCommand::LockElements {
        ids: vec![locked.clone()],
        lock: crate::message::LockState::Locked,
    });
    let ids = [free.clone(), lettered.clone(), locked];
    let press = |st: &mut ToileState| {
        st.handle_command(ToileCommand::SwitchText {
            ids: ids.to_vec(),
            edit: TextEdit::Weight(Weight::Bold),
        })
    };
    let is_bold = |st: &ToileState| {
        [&free, &lettered].map(|id| {
            let whole = shown(st, id).style.font.weight.is_bold();
            let letters = body(st, id).runs().any(|(_, look)| look.weight.is_some());
            (whole, letters)
        })
    };
    press(&mut st);
    assert_eq!(is_bold(&st), [(false, false); 2]);
    press(&mut st);
    assert_eq!(is_bold(&st), [(true, false); 2]);
    press(&mut st);
    assert_eq!(is_bold(&st), [(false, false); 2]);
}
