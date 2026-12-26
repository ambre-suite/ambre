//! The paste of another application on the bare board, driven through the view.

use super::*;
use crate::message::{ElementCreation, ForeignPaste, ToileError};
use crate::ui::paste::JustPasted;

/// The clipboard of another application.
fn foreign(text: &str, html: Option<&str>) -> ambre_bus::ClipboardBlob {
    ambre_bus::ClipboardBlob {
        text: text.to_owned(),
        html: html.map(str::to_owned),
        ..ambre_bus::ClipboardBlob::default()
    }
}

/// The content, the point and the token of the one paste the view sent.
fn asked(rig: &mut Rig) -> (ForeignPaste, Point, ambre_bus::Token<ElementCreation>) {
    let sent = rig.sent();
    match &sent[..] {
        [
            ToileCommand::PasteForeign {
                content,
                at,
                correlate: Some(token),
            },
        ] => (content.clone(), *at, *token),
        other => panic!("one paste: {other:?}"),
    }
}

/// `TOILE-366`, `TOILE-UI-528`: a text pasted on the bare board leaves with
/// the point under the pointer. The note it makes is selected.
#[test]
fn a_pasted_text_leaves_with_its_point_and_its_note_is_selected() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view.last_pointer = Point::new(700.0, 500.0);
    rig.view
        .paste_clipboard(foreign("one\ntwo", None), PasteSource::Foreign);
    let (content, at, token) = asked(&mut rig);
    assert_eq!(content, ForeignPaste::Letters("one\ntwo".into()));
    assert_eq!(at, rig.view.cam.screen_to_world() * rig.view.last_pointer);

    rig.answer(ToileEvent::ElementCreated {
        id: eid("other"),
        correlate: None,
    });
    assert!(rig.view.selection.is_empty(), "another creation");
    rig.answer(ToileEvent::ElementCreated {
        id: eid("new"),
        correlate: Some(token),
    });
    assert_eq!(rig.view.selection, [eid("new")]);
    assert_eq!(rig.view.just_pasted, JustPasted::Note(eid("new")));
    assert!(rig.view.editor.is_none(), "the note is not under edit");
}

/// `TOILE-355`: a page leaves with its text beside it.
#[test]
fn a_page_leaves_with_its_text() {
    let mut rig = Rig::new();
    rig.view
        .paste_clipboard(foreign("text", Some("<p>page</p>")), PasteSource::Foreign);
    let (content, ..) = asked(&mut rig);
    assert_eq!(
        content,
        ForeignPaste::Page {
            text: "text".to_owned(),
            html: "<p>page</p>".to_owned(),
        }
    );
}

/// `TOILE-359`: the user is told of a clipboard with nothing to read, and of
/// each refusal of the board.
#[test]
fn a_paste_that_lands_nothing_is_told() {
    let mut rig = Rig::new();
    rig.view
        .paste_clipboard(foreign("", None), PasteSource::Foreign);
    assert!(rig.sent().is_empty());
    assert_eq!(rig.notices.take().len(), 1);
    for error in [
        ToileError::NoteTooLong,
        ToileError::TooManyNotes,
        ToileError::NothingToPaste,
        ToileError::PastedPictureTooLarge,
        ToileError::PasteTooLarge,
    ] {
        rig.answer(ToileEvent::Error(error.clone()));
        assert_eq!(rig.notices.take().len(), 1, "{error:?}");
    }
}

/// `TOILE-UI-529`: the notes of a split are selected, unless the user selected
/// something else before the answer.
#[test]
fn the_notes_of_a_split_are_selected() {
    let notes = vec![eid("a"), eid("n1"), eid("n2")];
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.view.selection = vec![eid("a")];
    rig.answer(ToileEvent::NoteSplit(notes.clone()));
    assert_eq!(rig.view.selection, notes);

    rig.view.selection = vec![eid("b")];
    rig.answer(ToileEvent::NoteSplit(notes));
    assert_eq!(rig.view.selection, [eid("b")]);
}

/// `TOILE-UI-530`: the moment after a paste ends when the user changes the
/// board or the selection.
#[test]
fn the_moment_after_a_paste_ends_at_the_next_change() {
    let pasted = || {
        let mut rig = Rig::with_stickies(&[("a", A)]);
        rig.view
            .paste_clipboard(foreign("one\ntwo", None), PasteSource::Foreign);
        let (.., token) = asked(&mut rig);
        rig.answer(ToileEvent::ElementCreated {
            id: eid("a"),
            correlate: Some(token),
        });
        rig.frame();
        assert_eq!(rig.view.just_pasted, JustPasted::Note(eid("a")));
        rig
    };
    let mut rig = pasted();
    rig.view.apply_menu_command(crate::ui::menu::LOCK);
    assert_eq!(rig.view.just_pasted, JustPasted::No);

    let mut rig = pasted();
    rig.click(A.x1 + 400.0, A.y1 + 400.0);
    rig.frame();
    assert_eq!(rig.view.just_pasted, JustPasted::No);
}

/// A note `id` that holds `text`, selected on a board of its own.
fn holding(id: &str, text: &str) -> Rig {
    let mut rig = Rig::new();
    let mut note = sticky(id, A);
    note.geom = crate::message::DisplayGeom::Sticky(text.into());
    rig.show(vec![DisplayNode::Element(note.clone())]);
    rig.view.selection = vec![eid(id)];
    rig.frame();
    rig.view.selection_data = vec![note];
    rig.sent();
    rig
}

/// `TOILE-UI-531`: the command splits one note of two lines or more. Over
/// anything else it sends nothing, and the user is told why.
#[test]
fn the_split_command_takes_one_note_of_two_lines() {
    let split = crate::ui::menu::SPLIT_LINES;
    let mut rig = holding("a", "one\ntwo");
    rig.view.apply_menu_command(split);
    let sent = rig.sent();
    assert!(
        matches!(&sent[..], [ToileCommand::SplitNote { id }] if *id == eid("a")),
        "{sent:?}"
    );
    assert!(rig.notices.take().is_empty());

    let mut rig = holding("a", "one\n \n");
    rig.view.apply_menu_command(split);
    assert!(rig.sent().is_empty());
    assert_eq!(rig.notices.take().len(), 1);
}

/// `TOILE-UI-532`: the split leads the context bar right after the paste of a
/// note of two lines, and over no other selection.
#[test]
fn the_split_leads_the_bar_right_after_the_paste() {
    let lead = |rig: &Rig| {
        let bar = rig
            .view
            .float_bar_at(ambre_core::Point::new(Px::ZERO, Px::ZERO));
        bar.expect("a bar").lead
    };
    let mut rig = holding("a", "one\ntwo");
    assert_eq!(lead(&rig), None, "no paste came before");
    rig.view.just_pasted = JustPasted::Note(eid("a"));
    assert_eq!(lead(&rig), Some(crate::ui::menu::SPLIT_LINES));
    rig.view.apply_menu_command(crate::ui::menu::BRING_FRONT);
    assert_eq!(lead(&rig), None, "the next action ends it");

    let mut rig = holding("a", "one line");
    rig.view.just_pasted = JustPasted::Note(eid("a"));
    assert_eq!(lead(&rig), None);
}
