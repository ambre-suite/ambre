//! The signs inserted from the picker
//! (`features/ambre-spec-prose-special-characters.md section 4`).

use super::*;
use crate::message::mark::MarkRoot;
use crate::ui::commands as c;
use crate::ui::sign_picker::{SignPick, SignPicker};
use ambre_client_core::Sign;
use ambre_core::crdt::CrdtName as _;

fn insert(rig: &mut Rig, sign: char) {
    let sign = Sign::new(sign).unwrap();
    rig.input(ProseInput::SignPick(SignPick::Insert(sign)));
}

fn select(rig: &mut Rig, block: BlockId, from: u32, to: u32) {
    rig.ui.cursor = Some(CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::new(to),
        anchor: Some((block, Pos::<DocChar>::new(from))),
    });
}

/// `PROSE-FEAT-535`: a sign goes in as it is, where typing puts a form of its
/// own, and none starts a list or opens a menu.
#[test]
fn a_sign_goes_in_as_it_is() {
    let mut rig = Rig::new(&[""]);
    let block = rig.blocks()[0];
    caret_at(&mut rig, block, 0);
    rig.input(ProseInput::Format(c::INSERT_SIGN));
    assert_eq!(rig.ui.sign_picker, SignPicker::Open);
    for sign in ['/', '"', '\'', '-', ' ', '\u{a0}', ':', '\u{1d11e}'] {
        insert(&mut rig, sign);
        rig.deliver();
    }
    assert_eq!(
        rig.logic.text_of(&block).as_deref(),
        Some("/\"'- \u{a0}:\u{1d11e}")
    );
    assert!(!rig.ui.slash_menu().visible());
    assert_eq!(rig.ui.sign_picker, SignPicker::Open);
    rig.input(ProseInput::SignPick(SignPick::Close));
    assert_eq!(rig.ui.sign_picker, SignPicker::Closed);
}

/// `PROSE-FEAT-535`: a sign takes the place of the selection and the format of
/// the text around it. One undo takes the last one back.
#[test]
fn a_sign_takes_the_place_of_the_selection_in_its_format() {
    let mut rig = Rig::new(&["180 degrees"]);
    let block = rig.blocks()[0];
    select(&mut rig, block, 0, 11);
    rig.input(ProseInput::Format(c::BOLD));
    rig.deliver();
    select(&mut rig, block, 3, 11);
    insert(&mut rig, '\u{b0}');
    rig.deliver();
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("180\u{b0}"));
    let marks = format!("{:?}", rig.logic.marks_of(&block));
    assert_eq!(marks.matches("insert").count(), 1, "one run: {marks}");
    assert!(marks.contains(MarkRoot::Bold.as_str()), "{marks}");
}

/// `PROSE-FEAT-535`: while suggesting, a sign is proposed as typing is.
#[test]
fn a_sign_is_proposed_while_suggesting() {
    let mut rig = Rig::new(&["180"]);
    let block = rig.blocks()[0];
    rig.logic
        .set_user_id(ambre_core::id::Id::<ambre_core::id::User>::mint());
    rig.outbox.push(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    rig.deliver();
    caret_at(&mut rig, block, 3);
    insert(&mut rig, '\u{b0}');
    rig.deliver();
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("180\u{b0}"));
    let marks = format!("{:?}", rig.logic.marks_of(&block));
    assert_eq!(marks.matches("insert").count(), 2, "{marks}");
}

/// `PROSE-UI-733`: a caret that is nowhere opens no picker, and neither does a
/// reader.
#[test]
fn the_picker_opens_at_a_caret_of_a_writer_alone() {
    let mut rig = Rig::new(&["a"]);
    rig.ui.cursor = None;
    rig.input(ProseInput::Format(c::INSERT_SIGN));
    assert_eq!(rig.ui.sign_picker, SignPicker::Closed);
    let block = rig.blocks()[0];
    caret_at(&mut rig, block, 1);
    rig.ui.band.access = crate::ui::band::ReadsOnly::Reads;
    rig.input(ProseInput::Format(c::INSERT_SIGN));
    assert_eq!(rig.ui.sign_picker, SignPicker::Closed);
}
