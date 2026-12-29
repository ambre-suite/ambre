use super::*;
use crate::message::{Body, ClipElement, ClipValue, ElementKey};
use ambre_core::{ClipboardBytes, PasteForm, Payload};

fn blob(text: &str, html: Option<&str>, ambre: Option<Vec<u8>>) -> ClipboardBlob {
    ClipboardBlob {
        text: text.to_owned(),
        html: html.map(str::to_owned),
        ambre: ambre.map(Payload::<ClipboardBytes>::new),
        form: PasteForm::Rich,
    }
}

fn elements() -> ClipboardPayload {
    ClipboardPayload {
        elements: vec![ClipElement {
            fields: vec![(ElementKey::Locked, ClipValue::Bool(false))],
            notes: None,
            chart: None,
        }],
        connectors: Vec::new(),
        membership: Vec::new(),
        origin: kurbo::Rect::ZERO,
        pictures: Vec::new(),
    }
}

/// `TOILE-355`: the private bytes of a board win over the page and the text.
#[test]
fn the_private_bytes_of_a_board_win() {
    let bytes = postcard::to_allocvec(&elements()).expect("a payload encodes");
    assert_eq!(
        read(&blob("text", Some("<p>page</p>"), Some(bytes))),
        BoardPaste::Elements(elements())
    );
    let mut copied = crate::ui::text_clip::blob(Body::from("a copied text"));
    copied.html = Some("<p>page</p>".to_owned());
    assert_eq!(
        read(&copied),
        BoardPaste::Foreign(ForeignPaste::Letters("a copied text".into()))
    );
}

/// `TOILE-355`: the bytes of another application read as nothing here, and
/// its page and its text land. The second bytes are what a sheet writes for
/// the cells `A1` and `B1`, which decode as a board with no element.
#[test]
fn the_bytes_of_another_application_leave_the_page() {
    let origin = [0_u32, 0];
    let extent = [1_u32, 2];
    let cells = vec![(0_u32, "a text of 32 letters in one cell"), (0, "")];
    let sheet = postcard::to_allocvec(&(origin, extent, cells)).expect("the cells encode");
    let decoded = postcard::from_bytes::<ClipboardPayload>(&sheet).expect("the trap");
    assert!(decoded.elements.is_empty());
    for bytes in [b"APR1 of a document".to_vec(), sheet] {
        assert_eq!(
            read(&blob("text", Some("<p>page</p>"), Some(bytes))),
            BoardPaste::Foreign(ForeignPaste::Page {
                text: "text".to_owned(),
                html: "<p>page</p>".to_owned(),
            })
        );
    }
}

/// `TOILE-359`: a text alone lands as its letters, and a blank
/// clipboard as nothing.
#[test]
fn a_text_alone_lands_and_a_blank_one_does_not() {
    assert_eq!(
        read(&blob("one\ntwo", None, None)),
        BoardPaste::Foreign(ForeignPaste::Letters("one\ntwo".into()))
    );
    assert_eq!(read(&blob(" \n", None, None)), BoardPaste::Nothing);
    assert_eq!(read(&blob("", Some(" "), None)), BoardPaste::Nothing);
}

/// `TOILE-UI-530`: the moment after a paste starts with its own note, and ends at
/// the next change of the board or of the selection.
#[test]
fn the_moment_after_a_paste_ends_at_the_next_action() {
    let token = Token::FIRST;
    let (note, other) = (Id::from_text("n".to_owned()), Id::from_text("o".to_owned()));
    let pasted = || {
        JustPasted::No
            .step(PasteStep::Sent(token))
            .step(PasteStep::Created(&note, Some(token)))
    };
    assert_eq!(pasted(), JustPasted::Note(note.clone()));
    let alone = std::slice::from_ref(&note);
    assert_eq!(
        pasted().step(PasteStep::Selection(alone)),
        JustPasted::Note(note.clone())
    );
    assert_eq!(pasted().step(PasteStep::Edited), JustPasted::No);
    assert_eq!(pasted().step(PasteStep::Selection(&[])), JustPasted::No);
    assert_eq!(
        pasted().step(PasteStep::Selection(&[note.clone(), other.clone()])),
        JustPasted::No
    );
    // Another creation claims nothing.
    let sent = JustPasted::No.step(PasteStep::Sent(token));
    assert_eq!(
        sent.clone().step(PasteStep::Created(&other, None)),
        sent.clone()
    );
    assert_eq!(
        sent.clone()
            .step(PasteStep::Created(&other, Some(token.next()))),
        sent
    );
}

/// `TOILE-359`: each refusal of a paste or a split has its words, and the two
/// that name a limit name the one the board holds.
#[test]
fn each_refusal_is_told_with_the_limit_it_holds() {
    use crate::logic::state::{PASTED_NOTE_MAX, SPLIT_MAX};
    let words = |error| ambre_commands::shown(refusal(&error).expect("told")).to_owned();
    let digits = |text: String| -> String { text.chars().filter(char::is_ascii_digit).collect() };
    assert_eq!(
        digits(words(ToileError::NoteTooLong)),
        PASTED_NOTE_MAX.to_usize().to_string()
    );
    assert_eq!(
        digits(words(ToileError::TooManyNotes)),
        SPLIT_MAX.get().to_string()
    );
    for told in [
        ToileError::NothingToPaste,
        ToileError::PastedPictureTooLarge,
        ToileError::PasteTooLarge,
    ] {
        assert!(refusal(&told).is_some(), "{told:?}");
    }
    assert!(refusal(&ToileError::GroupNeedsTwo).is_none());
}
