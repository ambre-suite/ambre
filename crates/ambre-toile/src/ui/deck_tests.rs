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
