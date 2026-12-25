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

/// `TOILE-353`, `TOILE-UI-528`: a text pasted on the bare board leaves with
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
