//! A locked element under the pointer, driven through the view.

use super::*;
use crate::message::LockState;

/// A box on the empty side of the board, over which `A` lies.
const GROUND: Rect = Rect::new(-50.0, -50.0, 300.0, 300.0);

/// The sticky `id`, locked.
fn locked(id: &str, bounds: Rect) -> DisplayElement {
    let mut element = sticky(id, bounds);
    element.locked = LockState::Locked;
    element
}

/// `element` as a member of the group `group`.
fn member(mut element: DisplayElement, group: &str) -> DisplayElement {
    element.group = Some(eid(group));
    element
}

/// The node of the group `id`.
fn group(id: &str, lock: LockState) -> DisplayElement {
    let mut node = sticky(id, GROUND);
    node.kind = ElementKind::Group;
    node.geom = crate::message::DisplayGeom::Group;
    node.locked = lock;
    node
}

/// A board that holds `elements`, the backmost first.
fn board(elements: Vec<DisplayElement>) -> Rig {
    let mut rig = Rig::new();
    rig.show(elements.into_iter().map(DisplayNode::Element).collect());
    rig.sent();
    rig
}

/// `TOILE-UI-535`, `TOILE-UI-006`: a right-click over a locked element alone
/// selects it. A click and a marquee go on skipping it, and no drag from it
/// writes anything.
#[test]
fn a_right_click_alone_reaches_a_locked_element() {
    let mut rig = board(vec![locked("a", A), sticky("b", B)]);
    rig.click(50.0, 50.0);
    assert!(rig.view.selection.is_empty(), "a click skips it");
    rig.view.selection = vec![eid("b")];
    right_click(&mut rig, 50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
    assert!(rig.sent().is_empty(), "a right-click writes nothing");

    drag(&mut rig, (50.0, 50.0), (90.0, 90.0));
    let sent = rig.sent();
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, ToileCommand::MoveElements { .. })),
        "the drag moved it: {sent:?}"
    );
    rig.marquee((-20.0, -20.0), (600.0, 300.0));
    assert_eq!(rig.view.selection, [eid("b")], "the marquee skips it");
}

/// `TOILE-UI-535`: an element that is not locked wins over a locked one under
/// it and over a locked one above it.
#[test]
fn an_unlocked_element_wins_over_a_locked_one() {
    let mut rig = board(vec![locked("ground", GROUND), sticky("a", A)]);
    right_click(&mut rig, 50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
    right_click(&mut rig, 250.0, 250.0);
    assert_eq!(rig.view.selection, [eid("ground")]);

    let mut rig = board(vec![sticky("a", A), locked("film", GROUND)]);
    right_click(&mut rig, 50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
}

/// `TOILE-UI-535`: a locked group is selected as one from any member. A locked
/// member of a group that is not locked is selected alone, since the menu of
/// the group would unlock nothing.
#[test]
fn a_right_click_selects_what_holds_the_lock() {
    let mut rig = board(vec![
        group("outer", LockState::Unlocked),
        member(group("inner", LockState::Locked), "outer"),
        member(locked("a", A), "inner"),
    ]);
    rig.click(50.0, 50.0);
    assert!(rig.view.selection.is_empty(), "a click skips the group");
    right_click(&mut rig, 50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("inner")]);

    let mut rig = board(vec![
        group("outer", LockState::Unlocked),
        member(locked("a", A), "outer"),
    ]);
    right_click(&mut rig, 50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
}

/// `TOILE-UI-535`: the title of a locked frame answers a right-click and no
/// click, although the title lies outside the frame.
#[test]
fn the_title_of_a_locked_frame_answers_a_right_click() {
    let mut frame = locked("f", GROUND);
    frame.kind = ElementKind::Frame;
    frame.geom = crate::message::DisplayGeom::Frame("Slide".to_owned());
    let mut rig = board(vec![frame]);
    let title = (GROUND.x0 + 5.0, GROUND.y0 - 8.0);
    rig.click(title.0, title.1);
    assert!(rig.view.selection.is_empty(), "a click skips it");
    right_click(&mut rig, title.0, title.1);
    assert_eq!(rig.view.selection, [eid("f")]);
}

/// `TOILE-UI-536`: a finger held still over a locked element selects it and
/// opens the menu where it went down, once. Its lift is no tap. A finger that
/// moved first pans the board and opens nothing.
#[test]
fn a_finger_held_on_a_locked_element_opens_its_menu() {
    let mut rig = board(vec![locked("a", A)]);
    let at = rig.screen(50.0, 50.0);
    let clock = Instant::<PageLoad>::new;
    menu_opened_at();
    let _ = rig.view.touch_down(pointer(at.0, at.1), clock(1000.0));
    rig.view
        .plan_repaint(clock(1200.0), ambre_canvas::HudTick::Idle);
    assert_eq!(menu_opened_at(), None, "too short");
    rig.view
        .plan_repaint(clock(1600.0), ambre_canvas::HudTick::Idle);
    assert_eq!(rig.view.selection, [eid("a")]);
    assert_eq!(menu_opened_at(), Some(at));
    rig.view
        .plan_repaint(clock(1700.0), ambre_canvas::HudTick::Idle);
    assert_eq!(menu_opened_at(), None, "opened once");
    let _ = rig.view.touch_up(pointer(at.0, at.1), clock(1800.0));
    assert_eq!(rig.view.selection, [eid("a")], "the lift is no tap");

    rig.view.selection.clear();
    let _ = rig.view.touch_down(pointer(at.0, at.1), clock(3000.0));
    let _ = rig
        .view
        .touch_move(pointer(at.0 + 40.0, at.1), clock(3050.0));
    rig.view
        .plan_repaint(clock(3900.0), ambre_canvas::HudTick::Idle);
    assert_eq!(menu_opened_at(), None);
    assert!(rig.view.selection.is_empty());
}

/// `TOILE-UI-542`: a locked element selected by its menu opens no editor. A
/// letter over it stays a tool key, and neither `Enter` nor the Text entry
/// takes letters the board would refuse.
#[test]
fn a_locked_element_opens_no_editor() {
    let mut rig = board(vec![locked("a", A)]);
    right_click(&mut rig, 50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
    assert!(!rig.view.pipe_typing(), "a letter is a tool key");
    rig.key(Key::Char(KeyChar::X), ModifierKeys::NONE);
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.view.apply_menu_command(crate::ui::menu::EDIT_TEXT);
    assert!(rig.view.editor.is_none());
    assert!(writes(rig.sent()).is_empty());
}

/// `TOILE-033`: an arrow held on a locked element writes
/// nothing at each repeat, and says nothing.
#[test]
fn an_arrow_held_on_a_locked_element_does_nothing() {
    let mut wired = Wired::selecting(1);
    wired.rig.view.apply_menu_command(crate::ui::menu::LOCK);
    assert!(wired.pump(), "the lock is a write");
    wired.rig.frame();
    wired.pump();
    wired.rig.notices.take();
    let boxes = |wired: &Wired| -> Vec<_> { wired.elements().iter().map(|e| e.bounds).collect() };
    let before = boxes(&wired);
    for _ in 0..5 {
        wired.rig.key(Key::ArrowRight, ModifierKeys::NONE);
        assert!(!wired.pump(), "a repeat wrote");
        wired.rig.frame();
    }
    assert_eq!(boxes(&wired), before);
    assert!(wired.rig.notices.take().is_empty());
}

/// `CANVAS-119`: an undo that lands behind a modal, such as the palette,
/// changes what the reasons of the commands read. The view asks the data of the
/// selection again there, though it plans no frame.
#[test]
fn an_answer_behind_a_modal_reaches_the_reasons() {
    let mut wired = Wired::selecting(1);
    wired.rig.view.apply_menu_command(crate::ui::menu::LOCK);
    wired.settle();
    let locked = |wired: &Wired| wired.rig.view.menu_scope().locks;
    let before = locked(&wired);
    let undone = wired.state.handle_command(ToileCommand::Undo);
    let mut answers = undone.display;
    for _ in 0..4 {
        for event in answers.drain(..) {
            wired.rig.land(event);
        }
        wired.rig.view.hear();
        for command in wired.rig.sent() {
            answers.extend(wired.state.handle_command(command).display);
        }
    }
    assert_ne!(locked(&wired), before, "the reasons read the old lock");
}
