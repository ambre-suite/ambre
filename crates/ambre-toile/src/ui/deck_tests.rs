use super::*;

/// `TOILE-289`: a rename's debug form prints the name's length, none of it.
#[test]
fn a_rename_debug_form_prints_no_name() {
    let form = format!(
        "{:?}",
        DeckIntent::Rename(
            Id::<Frame>::from_text("f".to_owned()),
            "Q3 layoffs".to_owned()
        )
    );
    assert!(!form.contains("layoffs"), "{form}");
    assert!(form.contains(", 10 chars)"), "{form}");
}

fn frame(id: &str, name: &str) -> DeckFrame {
    DeckFrame {
        id: Id::<Frame>::from_text(id.to_owned()),
        name: name.to_owned(),
        items: ambre_core::Count::<crate::message::Elements>::new(0),
    }
}

fn rank(at: u32) -> Pos<Slide> {
    Pos::<Slide>::new(at)
}

fn ids(names: &[&str]) -> Vec<Id<Frame>> {
    names
        .iter()
        .map(|n| Id::<Frame>::from_text((*n).to_owned()))
        .collect()
}

#[test]
fn an_unnamed_frame_reads_by_rank() {
    assert_eq!(deck_label(&frame("a", ""), Pos::<Slide>::new(0)), "Frame 1");
    assert_eq!(
        deck_label(&frame("a", "   "), Pos::<Slide>::new(2)),
        "Frame 3"
    );
}

#[test]
fn a_named_frame_reads_by_name() {
    assert_eq!(
        deck_label(&frame("a", "Agenda"), Pos::<Slide>::new(4)),
        "Agenda"
    );
}

#[test]
fn adding_appends_and_a_frame_already_on_the_deck_writes_nothing() {
    let order = ids(&["a", "b"]);
    assert_eq!(
        add(&order, &Id::<Frame>::from_text("c".to_owned())),
        Some(ids(&["a", "b", "c"]))
    );
    assert_eq!(add(&order, &Id::<Frame>::from_text("b".to_owned())), None);
}

#[test]
fn removing_drops_that_rank_alone() {
    let order = ids(&["a", "b", "c"]);
    assert_eq!(remove(&order, rank(1)), Some(ids(&["a", "c"])));
    assert_eq!(
        remove(&order, rank(3)),
        None,
        "a rank past the deck is no slide"
    );
}

#[test]
fn shifting_swaps_with_the_neighbour() {
    let order = ids(&["a", "b", "c"]);
    assert_eq!(
        shift(&order, rank(1), Move::Up),
        Some(ids(&["b", "a", "c"]))
    );
    assert_eq!(
        shift(&order, rank(1), Move::Down),
        Some(ids(&["a", "c", "b"]))
    );
}

#[test]
fn shifting_past_either_end_writes_nothing() {
    let order = ids(&["a", "b"]);
    assert_eq!(shift(&order, rank(0), Move::Up), None);
    assert_eq!(shift(&order, rank(1), Move::Down), None);
    assert_eq!(shift(&order, rank(7), Move::Up), None);
}

/// `TOILE-UI-490`: a drag moves one slide to the rank it lands on, and the
/// others close up behind it. A drop on itself or past the end writes nothing.
#[test]
fn a_drag_moves_one_slide_to_its_new_rank() {
    let order = ids(&["a", "b", "c", "d"]);
    assert_eq!(
        move_to(&order, rank(0), rank(2)),
        Some(ids(&["b", "c", "a", "d"]))
    );
    assert_eq!(
        move_to(&order, rank(3), rank(1)),
        Some(ids(&["a", "d", "b", "c"]))
    );
    assert_eq!(move_to(&order, rank(1), rank(1)), None, "a drop on itself");
    assert_eq!(
        move_to(&order, rank(1), rank(4)),
        None,
        "a rank past the end"
    );
    assert_eq!(move_to(&order, rank(4), rank(0)), None, "no slide to move");
}

/// `TOILE-UI-490`: `Alt+Up` and `Alt+Down` step a slide row, and an arrow
/// alone or under another chord leaves the focus to move.
#[test]
fn alt_and_an_arrow_step_a_slide_row() {
    use ambre_commands::{Key, KeyBinding, ModifierKeys};
    let chord = |mods, key| row_step(KeyBinding::new(mods, key));
    assert_eq!(chord(ModifierKeys::ALT, Key::ArrowUp), Some(Move::Up));
    assert_eq!(chord(ModifierKeys::ALT, Key::ArrowDown), Some(Move::Down));
    assert_eq!(chord(ModifierKeys::NONE, Key::ArrowDown), None);
    assert_eq!(chord(ModifierKeys::ALT_SHIFT, Key::ArrowDown), None);
    assert_eq!(chord(ModifierKeys::ALT, Key::ArrowLeft), None);
}

/// `TOILE-UI-342`: the section lists what the show plays. With no written
/// order that is every frame, so nothing is left to add.
#[test]
fn the_section_lists_what_the_show_plays() {
    let unordered = DeckView {
        slides: Vec::new(),
        off_deck: vec![frame("a", ""), frame("b", "")],
        show: vec![frame("a", ""), frame("b", "")],
    };
    assert_eq!(rows(&unordered).len(), 2);
    assert!(pool(&unordered).is_empty(), "every frame is in the show");
    let ordered = DeckView {
        slides: vec![frame("b", "")],
        off_deck: vec![frame("a", "")],
        show: vec![frame("b", "")],
    };
    assert_eq!(rows(&ordered), &[frame("b", "")][..]);
    assert_eq!(pool(&ordered), &[frame("a", "")][..]);
}

/// `TOILE-UI-495`: the clock fires once the board has been quiet for the
/// wait, once, and each change pushes the moment back.
#[test]
fn the_picture_clock_waits_for_the_board_to_settle() {
    use ambre_core::{Instant, PageLoad};
    let at = Instant::<PageLoad>::new;
    let quiet = PICTURE_QUIET.get();
    let mut clock = PictureClock::default();
    assert!(!clock.fire(at(10_000.0)), "an idle clock never fires");
    clock.arm(at(0.0));
    clock.arm(at(100.0));
    assert!(!clock.fire(at(quiet)), "the second change pushed it back");
    assert!(clock.fire(at(100.0 + quiet)));
    assert!(!clock.fire(at(10_000.0)), "fired once");
}

/// `TOILE-UI-495`: a new picture replaces the one it redraws, and the stage
/// picture wins over the thumbnail. A frame that left the show drops its
/// pictures.
#[test]
fn the_pictures_follow_the_show() {
    use crate::message::PageTheme::Dark;
    use crate::message::SlidePictureSize::{Stage, Thumb};
    let png = |b: u8| SlidePng::new(ambre_core::Payload::new(vec![b]));
    let a = Id::<Frame>::from_text("a".to_owned());
    let b = Id::<Frame>::from_text("b".to_owned());
    let mut held = SlidePictures::default();
    held.insert(&a, (Thumb, Dark), png(1));
    held.insert(&a, (Thumb, Dark), png(2));
    assert_eq!(held.get(&a, Thumb).map(SlidePng::bytes), Some(&[2][..]));
    assert_eq!(held.best(&a).map(SlidePng::bytes), Some(&[2][..]));
    held.insert(&a, (Stage, Dark), png(3));
    assert_eq!(held.best(&a).map(SlidePng::bytes), Some(&[3][..]));
    held.insert(&b, (Thumb, Dark), png(4));
    held.retain(&[frame("b", "")]);
    assert!(held.best(&a).is_none(), "a left the show");
    assert!(held.best(&b).is_some());
}

/// `TOILE-UI-495`: the presenter view draws the current slide and the next
/// one, and the last slide alone.
#[test]
fn the_stage_holds_the_current_slide_and_the_next() {
    let show: Vec<_> = ["a", "b", "c"]
        .iter()
        .map(|id| Id::<Frame>::from_text((*id).to_owned()))
        .collect();
    assert_eq!(stage_frames(&show, Pos::new(1)), show[1..3].to_vec());
    assert_eq!(stage_frames(&show, Pos::new(2)), show[2..].to_vec());
    assert!(stage_frames(&show, Pos::new(3)).is_empty());
}

/// `TOILE-UI-495`: the pictures follow the theme of the page. A read
/// answers from the theme shown, and a switch back shows that theme's
/// pictures again, each theme kept apart.
#[test]
fn the_pictures_follow_the_theme_of_the_page() {
    use crate::message::PageTheme::{Dark, Light};
    use crate::message::SlidePictureSize::Thumb;
    let png = |b: u8| SlidePng::new(ambre_core::Payload::new(vec![b]));
    let a = Id::<Frame>::from_text("a".to_owned());
    let mut held = SlidePictures::default();
    held.show(Dark);
    held.insert(&a, (Thumb, Dark), png(1));
    held.insert(&a, (Thumb, Light), png(2));
    assert_eq!(held.get(&a, Thumb).map(SlidePng::bytes), Some(&[1][..]));
    held.show(Light);
    assert_eq!(held.get(&a, Thumb).map(SlidePng::bytes), Some(&[2][..]));
    held.retain(&[]);
    held.show(Dark);
    assert!(
        held.get(&a, Thumb).is_none(),
        "both themes drop a gone frame"
    );
}
