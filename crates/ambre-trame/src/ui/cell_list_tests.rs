use super::*;
use ambre_core::index::Pos;

fn page(x: f32, y: f32) -> Point<Px<Css>> {
    Point::new(Px::<Css>::new(x), Px::<Css>::new(y))
}

fn answer(values: &[&str], current: &str) -> TrameEvent {
    TrameEvent::CellList {
        row: Pos::new(1),
        col: Pos::new(2),
        values: values.iter().map(|v| (*v).to_owned()).collect(),
        current: current.to_owned(),
    }
}

/// `TRAME-UI-248`: the dropdown opens on the answer, where the view asked. It
/// marks the value the cell holds, and a pick writes one value to its cell.
#[test]
fn a_pick_writes_the_value_to_its_cell() {
    let mut list = CellList::Closed;
    assert!(matches!(
        list.ask(page(40.0, 60.0)),
        TrameCommand::RequestCellList
    ));
    assert_eq!(list.at(), None, "nothing shows before the answer");
    assert!(list.absorb(&answer(&["Paid", "Due", "Late"], "Due")));
    assert_eq!(list.at(), Some(page(40.0, 60.0)));
    let shown = list.shown().expect("the answer opens the dropdown");
    assert_eq!(shown.cell_name(), "C2");
    assert_eq!(shown.current, "Due");
    let Some(TrameCommand::SetCellsBatch { cells }) = list.pick(2) else {
        panic!("a pick writes the cell");
    };
    assert_eq!(
        cells,
        [(CellPos::new(Pos::new(1), Pos::new(2)), "Late".to_owned())]
    );
    assert_eq!(list, CellList::Closed, "a pick closes the dropdown");
}

/// `TRAME-UI-248`, `TRAME-UI-250`: an empty answer, or one nobody asked for,
/// opens nothing.
#[test]
fn an_empty_or_unasked_answer_opens_nothing() {
    let mut list = CellList::Closed;
    assert!(list.absorb(&answer(&["Paid"], "")));
    assert_eq!(list, CellList::Closed, "an answer nobody asked for");
    let _ = list.ask(page(0.0, 0.0));
    assert!(list.absorb(&answer(&[], "")));
    assert_eq!(list, CellList::Closed, "no list rule covers the cell");
    assert!(!list.absorb(&TrameEvent::DataReset), "not the answer");
    assert!(list.pick(0).is_none(), "a closed dropdown writes nothing");
}
