//! What a user does on a board, they take back by a control (`TOILE-UI-538`).
//!
//! Each case acts through a press and an entry the context menu or the palette
//! offers. It then loses the selection, opens the board again from its stored
//! bytes, and takes the act back the same way. An undo never counts.

use super::*;
use crate::ui::menu;

/// Where a user finds the control of an act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// The menu of the selection lists it.
    Menu,
    /// The command palette lists it.
    Palette,
}

/// One act and the act that takes it back.
struct Opposites {
    act: StaticKey<Commands>,
    back: StaticKey<Commands>,
    reach: Reach,
    /// Whether the board shows the act.
    done: fn(&[DisplayElement], &DisplayViewport) -> bool,
}

/// A point on the outline of the second rectangle of [`Wired::selecting`],
/// which has no fill, one on the first, and one no element holds.
const SHAPE: (f64, f64) = (200.0, 90.0);
const OTHER: (f64, f64) = (0.0, 40.0);
const NOWHERE: (f64, f64) = (-150.0, 260.0);

impl Wired {
    /// The board as another session opens it: from the stored bytes, with a
    /// view that has selected nothing.
    fn reopened(&self, user: Id<User>) -> Self {
        let mut state = crate::logic::ToileState::new();
        state.set_user_id(user);
        let events = state
            .import_snapshot(&self.state.export_snapshot())
            .expect("the board opens again");
        // Sync vouches for the signer of each stored write, so the authored
        // maps read (`AUTHOR-039`). One user wrote every session here.
        for peer in self.state.crdt().oplog_vv().keys() {
            state.admit_signer(
                ambre_core::PeerId::new(*peer),
                Some(user),
                ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]),
            );
        }
        let mut wired = Self {
            rig: Rig::new(),
            state,
        };
        for event in events {
            wired.rig.answer(event);
        }
        wired.pump();
        assert!(wired.rig.view.selection.is_empty());
        wired
    }

    /// Press the shape, as a user who wants to act on it does.
    fn pick_shape(&mut self) {
        self.rig.click(SHAPE.0, SHAPE.1);
        self.settle();
        assert!(
            !self.rig.view.selection.is_empty(),
            "the press selects none of {:?}",
            self.elements().iter().map(|e| e.bounds).collect::<Vec<_>>()
        );
    }

    /// Run the entry `id`, which the user finds where `reach` says.
    fn run(&mut self, id: StaticKey<Commands>, reach: Reach) {
        let view = &self.rig.view;
        let offered = match reach {
            Reach::Menu => menu::context_menu_ids(&view.menu_scope()).contains(&Some(id)),
            Reach::Palette => ambre_commands::find(crate::ui::commands::COMMANDS, id).is_some(),
        };
        assert!(offered, "{id:?} is not offered in the {reach:?}");
        self.rig.view.apply_menu_command(id);
        self.settle();
    }

    fn holds(&self, done: fn(&[DisplayElement], &DisplayViewport) -> bool) -> bool {
        done(&self.elements(), &self.rig.view.display)
    }
}

fn grouped(elements: &[DisplayElement], _: &DisplayViewport) -> bool {
    elements.iter().any(|e| e.group.is_some())
}

fn reacted(_: &[DisplayElement], board: &DisplayViewport) -> bool {
    !board.reactions.is_empty()
}

/// `TOILE-UI-538`: a group and a reaction each come off in a later session.
/// The user presses the element, then runs the opposite entry.
#[test]
fn an_act_on_a_selection_comes_off_after_the_board_is_opened_again() {
    let pairs = [
        Opposites {
            act: menu::GROUP,
            back: menu::UNGROUP,
            reach: Reach::Menu,
            done: grouped,
        },
        Opposites {
            act: menu::REACT_HEART,
            back: menu::REACT_HEART,
            reach: Reach::Palette,
            done: reacted,
        },
    ];
    for pair in pairs {
        let act = pair.act;
        let user = Id::<User>::mint();
        let mut wired = Wired::selecting(0);
        wired.state.set_user_id(user);
        // A group takes two elements, so the user adds a second by `Shift`.
        wired.pick_shape();
        wired.rig.shift_click(OTHER.0, OTHER.1);
        wired.settle();
        assert!(!wired.holds(pair.done), "{act:?} is done already");
        wired.run(act, pair.reach);
        assert!(wired.holds(pair.done), "{act:?} did nothing");

        wired.rig.click(NOWHERE.0, NOWHERE.1);
        wired.settle();
        assert!(wired.rig.view.selection.is_empty());

        let mut later = wired.reopened(user);
        assert!(later.holds(pair.done), "{act:?} was not stored");
        later.pick_shape();
        later.run(pair.back, pair.reach);
        // A reaction sits on each element, and the press picked one.
        if later.holds(pair.done) {
            later.rig.click(OTHER.0, OTHER.1);
            later.settle();
            later.run(pair.back, pair.reach);
        }
        assert!(!later.holds(pair.done), "{act:?} stays");
        assert!(!later.reopened(user).holds(pair.done), "{act:?} is back");
    }
}

/// `TOILE-UI-081`, `TOILE-UI-563`: one reaction on two pressed shapes puts the emoji on both.
#[test]
fn one_reaction_reaches_every_pressed_element() {
    let mut wired = Wired::selecting(0);
    wired.state.set_user_id(Id::<User>::mint());
    wired.pick_shape();
    wired.rig.shift_click(OTHER.0, OTHER.1);
    wired.settle();
    let selected = wired.rig.view.selection.clone();
    assert_eq!(selected.len(), 2, "the two presses select two shapes");
    wired.run(menu::REACT_HEART, Reach::Palette);
    let shown = &wired.rig.view.display.reactions;
    for id in &selected {
        assert!(
            shown.iter().any(|(target, _)| target == id),
            "{id:?} took no reaction"
        );
    }
}

/// `TOILE-FEAT-022`, `TOILE-UI-581`: a member votes for the note they press.
/// The entry reads pressed and the note counts them. Another member votes too,
/// and both count. The entry pressed again takes back the vote of this member
/// alone.
#[test]
fn a_member_votes_for_a_note_and_takes_the_vote_back() {
    use crate::message::{ToileCommand, VoteWeight, Voted};
    let mut wired = Wired::selecting_kind(0, ElementKind::Sticky);
    wired.state.set_user_id(Id::<User>::mint());
    wired.pick_shape();
    let votes = |wired: &Wired| {
        let view = &wired.rig.view;
        let menu = view.menu_scope().marks.holds(menu::VOTE);
        let panel = view.panel_model().expect("a selection").marks;
        assert_eq!(panel.holds(menu::VOTE), menu, "the panel and the menu");
        let counts = view.display.reactions.get(&view.selection[0]);
        let counts = counts.cloned().unwrap_or_default();
        assert_eq!(counts.own_vote == Voted::Yes, menu, "the chip and the menu");
        (menu, counts.vote_count.get())
    };
    assert_eq!(votes(&wired), (false, 0));
    wired.run(menu::VOTE, Reach::Menu);
    assert_eq!(votes(&wired), (true, 1));

    let mut other = crate::logic::ToileState::new();
    other.set_user_id(Id::<User>::mint());
    other
        .import_snapshot(&wired.state.export_snapshot())
        .expect("the board of the first member");
    // Logic learns who writes from the first signed delta of a member.
    wired.state.admit_signer(
        ambre_core::PeerId::new(other.crdt().peer_id()),
        other.user_id(),
        ambre_core::FixedBytes::from_array([0; 16]),
    );
    let update = other
        .handle_command(ToileCommand::ToggleReaction {
            targets: wired.rig.view.selection.clone(),
            kind: crate::message::ReactionKind::Vote(VoteWeight::ONE),
        })
        .update
        .expect("the second member votes");
    for event in wired.state.apply_remote(&update) {
        wired.rig.answer(event);
    }
    wired.settle();
    assert_eq!(votes(&wired), (true, 2), "each member counts");
    wired.run(menu::VOTE, Reach::Menu);
    assert_eq!(votes(&wired), (false, 1), "the other vote stands");
}

/// `TOILE-UI-581`: a shape and two notes offer no vote, and the command of the
/// palette writes none.
#[test]
fn a_vote_is_for_one_note_alone() {
    let offers = |wired: &Wired| {
        let view = &wired.rig.view;
        let marks = view.panel_model().expect("a selection").marks;
        let shown = menu::context_menu_ids(&view.menu_scope()).contains(&Some(menu::VOTE));
        assert_eq!(marks.votable == crate::ui::marks::Votable::Yes, shown);
        shown
    };
    let mut shape = Wired::selecting(0);
    shape.pick_shape();
    assert!(!offers(&shape));
    shape.run(menu::VOTE, Reach::Palette);
    assert!(shape.rig.view.display.reactions.is_empty());

    let mut notes = Wired::selecting_kind(0, ElementKind::Sticky);
    notes.pick_shape();
    assert!(offers(&notes));
    notes.rig.shift_click(OTHER.0, OTHER.1);
    notes.settle();
    assert_eq!(notes.rig.view.selection.len(), 2);
    assert!(!offers(&notes));
    notes.run(menu::VOTE, Reach::Palette);
    assert!(notes.rig.view.display.reactions.is_empty());
}

/// `TOILE-UI-571`: an emoji reads pressed in the menu and in the panel when
/// each pressed shape holds it from this user. The entry pressed again takes
/// it back.
#[test]
fn a_reaction_reads_pressed_when_every_pressed_element_holds_it() {
    let mut wired = Wired::selecting(0);
    wired.state.set_user_id(Id::<User>::mint());
    let pressed = |wired: &Wired| {
        let view = &wired.rig.view;
        let menu = view.menu_scope().marks.holds(menu::REACT_HEART);
        let panel = view.panel_model().expect("a selection").marks;
        assert_eq!(
            panel.holds(menu::REACT_HEART),
            menu,
            "the panel and the menu"
        );
        menu
    };
    wired.pick_shape();
    wired.settle();
    assert!(!pressed(&wired), "no reaction yet");
    wired.run(menu::REACT_HEART, Reach::Menu);
    wired.settle();
    assert!(pressed(&wired), "the one shape holds it");
    wired.rig.shift_click(OTHER.0, OTHER.1);
    wired.settle();
    assert!(!pressed(&wired), "the second shape does not");
    wired.run(menu::REACT_HEART, Reach::Menu);
    wired.settle();
    assert!(pressed(&wired), "both hold it");
    wired.run(menu::REACT_HEART, Reach::Menu);
    wired.settle();
    assert!(!pressed(&wired), "the second press takes it back");
}

/// `TOILE-FEAT-018`, `TOILE-UI-573`: two pressed shapes become one by the entry
/// of the menu, and the new one is the selection. On one shape the entry of
/// the palette sends nothing and says what it needs.
#[test]
fn two_pressed_shapes_become_one() {
    use crate::ui::combine;
    let count = |wired: &Wired| wired.state.element_count();
    let of = ambre_core::Count::<ambre_core::Elements>::new;
    for id in combine::ALL {
        let mut wired = Wired::selecting(0);
        wired.pick_shape();
        let one = wired.rig.view.selection.clone();
        wired.run(id, Reach::Palette);
        assert_eq!(wired.rig.notices.take().len(), 1, "{id:?} says why");
        assert_eq!(count(&wired), of(3), "{id:?} on one shape");
        assert_eq!(wired.rig.view.selection, one);

        wired.rig.shift_click(OTHER.0, OTHER.1);
        wired.settle();
        let sources = wired.rig.view.selection.clone();
        assert_eq!(sources.len(), 2);
        let scope = wired.rig.view.menu_scope();
        assert_eq!(scope.combines, combine::Combinable::Yes);
        wired.run(id, Reach::Menu);
        if id == combine::INTERSECT {
            // The two lie apart, so they cover nothing together.
            assert_eq!(count(&wired), of(3));
            continue;
        }
        assert_eq!(count(&wired), of(2), "{id:?}: one stands for two");
        let [made] = wired.rig.view.selection.as_slice() else {
            panic!("{id:?} selects {:?}", wired.rig.view.selection)
        };
        assert!(!sources.contains(made), "{id:?}");
        assert!(wired.elements().iter().any(|e| e.id == *made));
    }
}

/// `TOILE-UI-538`: a shape drawn with the tool leaves by the entry that
/// deletes it, in a later session, on a press.
#[test]
fn a_drawn_shape_is_deleted_after_the_board_is_opened_again() {
    fn drawn(elements: &[DisplayElement], _: &DisplayViewport) -> bool {
        elements
            .iter()
            .any(|e| e.bounds == Rect::new(-120.0, 160.0, -20.0, 220.0))
    }
    let user = Id::<User>::mint();
    let mut wired = Wired::selecting(0);
    let tool = Tool::Shape(crate::message::DrawnShape::Rectangle);
    wired.rig.view.set_tool(tool);
    wired.rig.marquee((-120.0, 160.0), (-20.0, 220.0));
    wired.settle();
    assert!(wired.holds(drawn), "the drag drew nothing");

    let mut later = wired.reopened(user);
    later.rig.click(-120.0, 190.0);
    later.settle();
    later.run(menu::DELETE, Reach::Menu);
    assert!(!later.reopened(user).holds(drawn), "the shape is back");
}

/// `TOILE-UI-538`: an element put in a frame leaves it by the entry of the
/// same menu, in a later session, on a press.
#[test]
fn an_element_put_in_a_frame_leaves_it_after_the_board_is_opened_again() {
    fn framed(elements: &[DisplayElement], _: &DisplayViewport) -> bool {
        elements.iter().any(|e| e.frame.is_some())
    }
    let user = Id::<User>::mint();
    let mut wired = Wired::selecting(0);
    wired.state.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Frame,
        at: kurbo::Point::new(180.0, 20.0),
        size: kurbo::Size::new(180.0, 160.0),
        content: crate::logic::InitContent::None,
        fill: None,
        correlate: None,
    });
    let mut wired = wired.reopened(user);
    // The frame covers the shape, so the user sends it behind.
    wired.pick_shape();
    wired.run(menu::SEND_BACK, Reach::Menu);
    wired.rig.click(NOWHERE.0, NOWHERE.1);
    wired.settle();
    wired.pick_shape();
    wired.run(menu::ADD_TO_FRAME, Reach::Menu);
    assert!(wired.holds(framed), "the frame took nothing");

    let mut later = wired.reopened(user);
    later.pick_shape();
    later.run(menu::REMOVE_FROM_FRAME, Reach::Menu);
    assert!(!later.reopened(user).holds(framed), "the frame kept it");
}

/// `TOILE-UI-538`: a link comes off by the entry of the palette, in a later
/// session, on a press.
#[test]
fn a_link_comes_off_after_the_board_is_opened_again() {
    fn linked(elements: &[DisplayElement], _: &DisplayViewport) -> bool {
        elements.iter().any(|e| e.link.is_some())
    }
    let user = Id::<User>::mint();
    let mut wired = Wired::selecting(0);
    wired.pick_shape();
    let id = wired.rig.view.selection[0].clone();
    // The dialog of the shell sends this on its confirm.
    let link = Some(LinkTarget::Url("https://example.org/".into()));
    assert!(wired.rig.view.send_edit(ToileCommand::SetLink { id, link }));
    wired.settle();
    assert!(wired.holds(linked));

    let mut later = wired.reopened(user);
    later.pick_shape();
    later.run(crate::ui::menu_bar::LINK_CLEAR, Reach::Palette);
    assert!(!later.reopened(user).holds(linked), "the link stays");
}

/// The pair this board still owes. No press reaches a locked
/// element, so the entry that unlocks it is out of reach in a later session.
/// The story "A locked element can be unlocked" turns this case into one of
/// the above.
#[test]
fn a_locked_element_still_owes_its_way_back() {
    let user = Id::<User>::mint();
    let mut wired = Wired::selecting(0);
    wired.pick_shape();
    wired.run(menu::LOCK, Reach::Menu);

    let mut later = wired.reopened(user);
    later.rig.click(SHAPE.0, SHAPE.1);
    later.settle();
    assert!(later.rig.view.selection.is_empty(), "the press selects it");
}
