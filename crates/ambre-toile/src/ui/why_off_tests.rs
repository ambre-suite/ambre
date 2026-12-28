//! The reasons of the board, for each kind of selection.

use super::*;
use crate::ui::menu::LockMix;

/// A selection of `count` elements in the lock state `locks`.
fn held(count: u32, locks: LockMix) -> CtxScope {
    CtxScope {
        site: ClickSite::Selection,
        count: Count::new(count),
        locks,
        ..CtxScope::default()
    }
}

/// `TOILE-UI-593`: with nothing selected, each command of the selection asks
/// for an object.
#[test]
fn an_empty_selection_asks_for_an_object() {
    let empty = CtxScope::default();
    for id in [
        menu::CUT,
        menu::COPY,
        menu::DUPLICATE,
        menu::DELETE,
        menu::BRING_FRONT,
        menu::LOCK,
        menu::UNLOCK,
        menu::ADD_TO_FRAME,
        menu::REMOVE_FROM_FRAME,
        menu::REACT_HEART,
        menu_bar::ZOOM_TO_SELECTION,
    ] {
        assert_eq!(empty.why_off(id), Some(NOTHING), "{id:?}");
    }
    for id in [menu::PASTE, menu::SELECT_ALL, menu_bar::GRID] {
        assert_eq!(empty.why_off(id), None, "{id:?}");
    }
}

/// `TOILE-UI-593`: an alignment asks for two objects, and a distribution for
/// three.
#[test]
fn a_command_of_several_asks_for_them() {
    let on = |count, id| held(count, LockMix::Unlocked).why_off(id);
    for id in [menu::GROUP, menu::ALIGN_LEFT, menu::ALIGN_BOTTOM] {
        assert_eq!(on(1, id), Some(NO_TWO));
        assert_eq!(on(2, id), None);
    }
    for id in [menu::DISTRIBUTE_H, menu::DISTRIBUTE_V] {
        assert_eq!(on(2, id), Some(NO_THREE));
        assert_eq!(on(3, id), None);
    }
    assert_eq!(on(2, menu_bar::LINK_SET), Some(NO_LONE));
    assert_eq!(on(1, menu_bar::LINK_SET), None);
}

/// `TOILE-UI-593`: a locked selection says so, and one unlocked object in it
/// is enough.
#[test]
fn a_locked_selection_says_so() {
    for id in [
        menu::CUT,
        menu::DELETE,
        menu::SEND_BACK,
        menu::LOCK,
        menu::ALIGN_TOP,
    ] {
        assert_eq!(held(3, LockMix::Locked).why_off(id), Some(LOCKED), "{id:?}");
        assert_eq!(held(3, LockMix::Both).why_off(id), None, "{id:?}");
    }
    assert_eq!(held(1, LockMix::Locked).why_off(menu::COPY), None);
    assert_eq!(held(1, LockMix::Locked).why_off(menu::UNLOCK), None);
    let unlocked = held(1, LockMix::Unlocked);
    assert_eq!(unlocked.why_off(menu::UNLOCK), Some(NOT_LOCKED));
}

/// `TOILE-UI-593`: a command of one kind of object asks for that kind.
#[test]
fn a_command_of_a_kind_asks_for_that_kind() {
    let shape = held(1, LockMix::Unlocked);
    for (id, why) in [
        (menu::UNGROUP, NO_GROUP),
        (menu::ADD_TO_FRAME, NO_FRAME_AROUND),
        (menu::REMOVE_FROM_FRAME, IN_NO_FRAME),
        (menu::EXPORT_FRAME_PNG, NO_FRAME),
        (menu::EDIT_TEXT, NO_TEXT),
        (menu::SPLIT_LINES, NO_LINES),
        (menu::VOTE, NO_NOTE),
        (menu_bar::LINK_CLEAR, NO_LINK),
        (combine::UNITE, NO_SHAPES),
        (arrow::LINE_ELBOW, NO_ARROW),
        (arrow::HEAD_END, NO_ARROW),
    ] {
        assert_eq!(shape.why_off(id), Some(why), "{id:?}");
    }
    let group = CtxScope {
        groups: GroupHeld::Group,
        framed: FrameHeld::Framed,
        text: Openable::Yes,
        lines: NoteLines::Splits,
        combines: Combinable::Yes,
        arrows: Count::new(1),
        ..shape
    };
    for id in [
        menu::UNGROUP,
        menu::REMOVE_FROM_FRAME,
        menu::EDIT_TEXT,
        menu::SPLIT_LINES,
        combine::INTERSECT,
        arrow::LINE_STRAIGHT,
    ] {
        assert_eq!(group.why_off(id), None, "{id:?}");
    }
}

/// `TOILE-UI-593`: an arrow alone keeps its order and its deletion.
#[test]
fn an_arrow_alone_keeps_its_order() {
    let arrow = CtxScope {
        site: ClickSite::Selection,
        arrows: Count::new(1),
        ..CtxScope::default()
    };
    assert_eq!(arrow.why_off(menu::DELETE), None);
    assert_eq!(arrow.why_off(menu::BRING_FRONT), None);
    assert_eq!(arrow.why_off(arrow::HEAD_START), None);
    assert_eq!(arrow.why_off(menu::DUPLICATE), Some(NOTHING));
}
