//! The keys of a selected picture, and what ends its selection
//! (`features/ambre-spec-prose-images.md section 4`).

use super::*;
use crate::logic::document::picture::{ImageRecord, read_image};
use crate::logic::outcome::tree_id;
use ambre_core::Point;

/// What the document holds of the picture, `None` once it is removed.
fn stored(rig: &Rig, picture: BlockId) -> Option<ImageRecord> {
    let tree = crate::logic::document::blocks(rig.logic.crdt());
    read_image(&tree, &tree_id(picture))
}

fn removes(rig: &Rig, picture: BlockId) -> bool {
    rig.sent == [ProseCommand::DeleteBlock { block_id: picture }]
}

/// The middle of the picture, on the canvas.
fn middle(rig: &Rig, frame: PictureBox) -> (f32, f32) {
    on_canvas(
        rig,
        frame.origin.x + frame.size.width / 2.0,
        frame.origin.y + frame.size.height / 2.0,
    )
}

/// Take the bottom right corner of the selected picture and drag it out.
fn drag_corner(rig: &mut Rig, frame: PictureBox) -> (f32, f32) {
    let (x, y) = on_canvas(
        rig,
        frame.origin.x + frame.size.width,
        frame.origin.y + frame.size.height,
    );
    assert!(rig.press((x, y), false, Instant::<PageLoad>::new(20_000.0)));
    assert!(drag(rig, (x + 100.0, y + 10.0)));
    (x + 100.0, y + 10.0)
}

/// `PROSE-UI-510`, `PROSE-UI-505`, `PROSE-UI-520`: Delete and Backspace each remove the
/// picture and no text. The caret stays where the press put it, with nothing
/// selected, even after a double press. One undo gives the picture back whole.
#[test]
fn delete_and_backspace_remove_the_picture_and_one_undo_gives_it_back() {
    for key in [ProseKey::Delete, ProseKey::Backspace] {
        for presses in [1, 2] {
            let (mut rig, picture, _) = picture_rig();
            let text = rig.blocks()[0];
            for command in [
                ProseCommand::ResizeImage {
                    block_id: picture,
                    size: ambre_core::Size::new(Px::<Doc>::new(120.0), Px::<Doc>::new(90.0)),
                    lock_aspect: crate::message::AspectLock::Free,
                },
                ProseCommand::SetImageAlt {
                    block_id: picture,
                    alt: ambre_core::Validated::new("a red square"),
                },
                ProseCommand::SetImageCaption {
                    block_id: picture,
                    caption: ambre_core::Validated::new("Figure 1"),
                },
            ] {
                rig.logic.handle_command(command);
            }
            let frame = aligned(&mut rig, picture, ImageAlign::Center);
            let whole = stored(&rig, picture).expect("a picture");
            for press in 0..presses {
                select_picture(&mut rig, frame, 10_000.0 + f64::from(press) * 100.0);
            }
            let caret = rig.caret();
            rig.sent.clear();

            assert!(rig.key(key, false, false));
            assert!(removes(&rig, picture), "{key:?}: {:?}", rig.sent);
            assert_eq!(rig.ui.selection(), None);
            rig.deliver();
            rig.lay();
            assert_eq!(stored(&rig, picture), None);
            assert_eq!(
                rig.logic.text_of(&text).as_deref(),
                Some("before the picture")
            );
            assert_eq!(
                (rig.caret().block_id, rig.caret().offset),
                (caret.block_id, caret.offset)
            );
            assert!(handles_drawn(&mut rig).0.is_empty());

            rig.key(ProseKey::Undo, false, true);
            rig.deliver();
            rig.lay();
            assert_eq!(stored(&rig, picture), Some(whole), "{key:?}");
        }
    }
}

/// `PROSE-UI-506`: Escape during a drag of a handle ends the drag. The moves
/// and the release after it send nothing. The picture stays selected at its
/// size, and a second Escape leaves it.
#[test]
fn escape_cancels_a_handle_drag_and_nothing_is_sent() {
    let (mut rig, picture, frame) = picture_rig();
    select_picture(&mut rig, frame, 10_000.0);
    rig.sent.clear();
    let caret = rig.ui.cursor;
    let (x, y) = drag_corner(&mut rig, frame);
    assert!(rig.key(ProseKey::Escape, false, false));
    drag(&mut rig, (x + 40.0, y + 40.0));
    rig.input(ProseInput::Release);
    assert_eq!(rig.sent, vec![]);
    assert_eq!(rig.ui.cursor, caret);
    assert_eq!(rig.ui.picture_selected(), Some(picture));
    let (squares, outlines) = handles_drawn(&mut rig);
    assert_eq!(squares.len(), 8);
    assert!(outlines.iter().any(|rect| same_rect(*rect, frame)));
    rig.key(ProseKey::Escape, false, false);
    assert_eq!(rig.ui.picture_selected(), None);
    assert!(stored(&rig, picture).is_some());
}

/// `PROSE-UI-510`: Delete during a drag of a handle removes the picture, and
/// the release resizes nothing.
#[test]
fn delete_during_a_handle_drag_removes_the_picture() {
    let (mut rig, picture, frame) = picture_rig();
    select_picture(&mut rig, frame, 10_000.0);
    rig.sent.clear();
    drag_corner(&mut rig, frame);
    rig.key(ProseKey::Delete, false, false);
    rig.input(ProseInput::Release);
    assert!(removes(&rig, picture), "{:?}", rig.sent);
}

/// `PROSE-UI-507`: a peer removes the picture while it is selected, or while
/// a handle is dragged. The handles go and the release sends nothing. The
/// picture that comes back is not selected.
#[test]
fn a_picture_a_peer_removes_ends_its_selection_and_its_drag() {
    for dragging in [false, true] {
        let (mut rig, picture, frame) = picture_rig();
        select_picture(&mut rig, frame, 10_000.0);
        rig.sent.clear();
        if dragging {
            drag_corner(&mut rig, frame);
        }
        rig.logic
            .handle_command(ProseCommand::DeleteBlock { block_id: picture });
        rig.lay();
        assert!(handles_drawn(&mut rig).0.is_empty(), "drag {dragging}");
        rig.input(ProseInput::Release);
        assert_eq!(rig.sent, vec![]);
        rig.logic.handle_command(ProseCommand::Undo);
        rig.lay();
        assert!(stored(&rig, picture).is_some());
        assert_eq!(rig.ui.picture_selected(), None);
    }
}

/// `PROSE-UI-508`: while suggesting, the engine refuses the removal. The
/// picture stays, selected, so a second key takes no letter of the text.
#[test]
fn delete_leaves_the_picture_while_suggesting() {
    let (mut rig, picture, frame) = picture_rig();
    rig.logic
        .set_user_id(ambre_core::id::Id::<ambre_core::id::User>::mint());
    rig.take_sent(vec![ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    }]);
    rig.deliver();
    select_picture(&mut rig, frame, 10_000.0);
    for _ in 0..2 {
        rig.sent.clear();
        rig.key(ProseKey::Backspace, false, false);
        assert!(removes(&rig, picture), "{:?}", rig.sent);
        rig.deliver();
        rig.lay();
        assert!(stored(&rig, picture).is_some());
        assert_eq!(rig.ui.picture_selected(), Some(picture));
    }
    assert!(rig.logic.suggestions().is_empty());
}

/// `PROSE-UI-509`: text that enters by an input method, a paste or a drop
/// leaves the picture, as a typed letter does. Backspace then takes a letter.
#[test]
fn text_that_enters_any_way_leaves_the_picture() {
    let paste = ProseInput::Paste {
        text: "e".to_owned(),
        html: None,
        rich: None,
    };
    let (rig, _, _) = picture_rig();
    let (x, y) = rig.point_of(rig.blocks()[0], 3);
    let drop = ProseInput::Drop {
        at: view_at(x, y),
        text: "e".to_owned(),
    };
    for input in [
        ProseInput::Text("e".to_owned()),
        ProseInput::ComposeEnd("e".to_owned()),
        paste,
        drop,
    ] {
        let (mut rig, picture, frame) = picture_rig();
        let text = rig.blocks()[0];
        select_picture(&mut rig, frame, 10_000.0);
        rig.input(input.clone());
        rig.deliver();
        rig.lay();
        rig.key(ProseKey::Backspace, false, false);
        rig.deliver();
        rig.lay();
        assert!(stored(&rig, picture).is_some(), "{input:?}");
        assert_eq!(
            rig.logic.text_of(&text).as_deref(),
            Some("before the picture"),
            "{input:?}"
        );
    }
    let (mut rig, _, frame) = picture_rig();
    select_picture(&mut rig, frame, 10_000.0);
    rig.input(ProseInput::Compose("e".to_owned()));
    assert_eq!(rig.ui.picture_selected(), None);
}

/// `PROSE-UI-509`: a range of text a Shift press or a drag off the picture
/// selects is what Delete takes. A pointer that shakes on the picture keeps it.
#[test]
fn a_range_of_text_leaves_the_picture() {
    let (mut rig, picture, frame) = picture_rig();
    let text = rig.blocks()[0];
    let start = rig.point_of(text, 0);
    rig.press(start, false, Instant::<PageLoad>::new(1_000.0));
    rig.input(ProseInput::Release);
    let at = middle(&rig, frame);
    rig.press(at, true, Instant::<PageLoad>::new(10_000.0));
    assert_eq!(rig.ui.picture_selected(), None);
    assert!(rig.ui.selection().is_some());
    rig.input(ProseInput::Release);

    rig.press(at, false, Instant::<PageLoad>::new(20_000.0));
    drag(&mut rig, (at.0 + 60.0, at.1 + 30.0));
    assert_eq!(rig.ui.picture_selected(), Some(picture), "still on it");
    drag(&mut rig, start);
    assert_eq!(rig.ui.picture_selected(), None);
    assert!(rig.ui.selection().is_some());
    rig.input(ProseInput::Release);
    rig.sent.clear();
    rig.key(ProseKey::Delete, false, false);
    assert!(!removes(&rig, picture), "{:?}", rig.sent);
}

/// `PROSE-UI-517`: a press on a failed picture asks for it
/// again and selects it, so Delete can remove it.
#[test]
fn a_failed_picture_is_selected_and_delete_removes_it() {
    let (mut rig, picture, frame) = picture_rig();
    let address = stored(&rig, picture).and_then(|record| record.address);
    rig.ui
        .apply_event(&crate::message::ProseEvent::PictureState {
            content_hash: address.expect("an address"),
            shown: crate::message::PictureShown::Failed(crate::message::MediaFailure::Unavailable),
            blocks: vec![picture],
        });
    rig.sent.clear();
    select_picture(&mut rig, frame, 10_000.0);
    assert_eq!(
        rig.sent,
        [ProseCommand::RetryImageLoad { block_id: picture }]
    );
    assert_eq!(rig.ui.picture_selected(), Some(picture));
    rig.sent.clear();
    rig.key(ProseKey::Delete, false, false);
    assert!(removes(&rig, picture), "{:?}", rig.sent);
}

/// `PROSE-UI-511`: a copy takes the selected picture and no text, even after
/// a double press, and leaves it selected.
#[test]
fn a_copy_takes_the_selected_picture_and_keeps_it_selected() {
    for presses in [1, 2] {
        let (mut rig, picture, frame) = picture_rig();
        for press in 0..presses {
            select_picture(&mut rig, frame, 10_000.0 + f64::from(press) * 100.0);
        }
        rig.sent.clear();
        assert!(rig.ui.copies_something());
        assert!(rig.input(ProseInput::Copy(ClipboardWrite::Copy)));
        assert!(
            matches!(rig.sent[..], [ProseCommand::CopyPicture(_, block)] if block == picture),
            "{:?}",
            rig.sent
        );
        assert_eq!(rig.ui.picture_selected(), Some(picture));
    }
}

/// `PROSE-UI-518`: a cut copies the picture, then removes it, and a paste
/// puts it back where it stood. One undo of the cut does too.
#[test]
fn a_cut_picture_comes_back_by_a_paste_or_by_one_undo() {
    for undo in [false, true] {
        let (mut rig, picture, frame) = picture_rig();
        let whole = stored(&rig, picture);
        select_picture(&mut rig, frame, 10_000.0);
        rig.sent.clear();
        assert!(rig.input(ProseInput::Copy(ClipboardWrite::Cut)));
        assert!(matches!(
            rig.sent[..],
            [
                ProseCommand::CopyPicture(..),
                ProseCommand::DeleteBlock { .. }
            ]
        ));
        rig.deliver();
        rig.lay();
        assert_eq!(rig.blocks().len(), 1);
        if undo {
            rig.key(ProseKey::Undo, false, true);
        } else {
            let read = rig.ui.poll_clipboard().expect("the copy was answered");
            let input = rig.ui.paste_input(read, PasteSource::Own);
            assert!(rig.input(input));
        }
        rig.deliver();
        rig.lay();
        assert_eq!(stored(&rig, rig.blocks()[1]), whole, "undo {undo}");
    }
}

/// `PROSE-UI-519`: a cut whose copy found no room removes no picture.
#[test]
fn a_cut_whose_copy_was_refused_removes_no_picture() {
    let (mut rig, picture, frame) = picture_rig();
    select_picture(&mut rig, frame, 10_000.0);
    let mut sent = Vec::new();
    let _ = rig
        .ui
        .handle_input(&ProseInput::Copy(ClipboardWrite::Cut), &mut |command| {
            sent.push(command);
            SendResult::Dropped
        });
    assert!(matches!(sent[..], [ProseCommand::CopyPicture(..)]));
    assert_eq!(rig.ui.picture_selected(), Some(picture));
}

/// `PROSE-UI-521`: while the picture is being stored, the keys still type.
#[test]
fn typing_goes_on_while_a_pasted_picture_is_stored() {
    let (mut source, picture, _) = picture_rig();
    source.logic.set_document_id(ambre_core::id::Id::mint());
    source.logic.handle_command(ProseCommand::CopyPicture(
        ambre_bus::CopyTicket::FIRST,
        picture,
    ));
    let mut copy = source.logic.take_copied_pictures().expect("a copy");
    let mut file = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(3, 3)
        .write_to(&mut file, image::ImageFormat::Png)
        .expect("a PNG");
    copy.take_file(Some(ambre_core::Payload::new(file.into_inner())));
    let Some(crate::message::ProseEvent::Clipboard { payload, .. }) = copy.completed() else {
        panic!("a copy answers with the clipboard");
    };
    let mut rig = Rig::new(&["hello"]);
    let block = rig.blocks()[0];
    rig.ui.cursor = Some(CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::new(5),
        anchor: None,
    });
    rig.input(ProseInput::Paste {
        text: String::new(),
        html: None,
        rich: Some(payload),
    });
    rig.deliver();
    rig.input(ProseInput::Text("!".to_owned()));
    rig.deliver();
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("hello!"));
}

/// Hold a finger at `at` for `held` milliseconds. Answers where the menu opens.
fn hold(rig: &mut Rig, at: (f32, f32), held: f64) -> Option<Point<Px<View>>> {
    let ms = Instant::<PageLoad>::new;
    let at = Point::new(Px::<View>::new(at.0), Px::<View>::new(at.1));
    rig.ui.menu_at = None;
    rig.ui.touch_down(at, ms(30_000.0));
    assert_eq!(rig.ui.touch_up(ms(30_000.0 + held)), Some(at), "a tap");
    rig.ui.menu_at
}

/// `PROSE-UI-648`: a finger held on a picture asks for the page menu there. A
/// short tap asks for none.
#[test]
fn a_long_press_on_a_picture_asks_for_its_menu() {
    let (mut rig, _, frame) = picture_rig();
    let at = middle(&rig, frame);
    assert_eq!(hold(&mut rig, at, 100.0), None);
    let asked = hold(&mut rig, at, 600.0).expect("a menu");
    assert_eq!((asked.x.get(), asked.y.get()), at);
}

/// `PROSE-UI-648`: a finger held on a table of contents asks for the page menu
/// there.
#[test]
fn a_long_press_on_a_table_of_contents_asks_for_its_menu() {
    let (mut rig, toc) = contents();
    let at = rig.point_of(toc, 1);
    assert_eq!(hold(&mut rig, at, 100.0), None);
    assert!(hold(&mut rig, at, 600.0).is_some());
}
