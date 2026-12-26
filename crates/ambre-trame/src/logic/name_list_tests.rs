use super::*;
use crate::logic::test_support::name;
use crate::message::Formulas;
use ambre_core::Count;

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::new(row), Pos::new(col))
}

/// A sheet with 1, 2 and 3 in A1:A3 under the name `total`, and `Rate` on B1.
fn named(peer: u64) -> TrameState {
    let mut state = TrameState::with_peer(ambre_core::PeerId::new(peer));
    for row in 0..3 {
        state.enter_text(Pos::new(row), Pos::new(0), (row + 1).to_string());
    }
    state.enter_text(Pos::new(0), Pos::new(1), "0.2".to_owned());
    for (text, reference) in [("total", "A1:A3"), ("Rate", "B1")] {
        state.handle_command(TrameCommand::DefineName {
            name: name(text),
            reference: reference.to_owned(),
        });
    }
    state
}

/// The names the last of `events` lists, each with the text of its cells.
fn listed(events: &[TrameEvent]) -> Vec<(String, String)> {
    let names = events.iter().rev().find_map(|e| match e {
        TrameEvent::Names(names) => Some(names),
        _ => None,
    });
    names
        .expect("the names are told")
        .iter()
        .map(|n| (n.name.as_str().to_owned(), n.reference.clone()))
        .collect()
}

fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

/// `TRAME-412`: the list follows a definition, an insert, a rename and a
/// delete, in alphabetical order whatever the case.
#[test]
fn the_list_follows_each_change_of_a_name() {
    let mut state = named(1);
    let told = state.handle_command(TrameCommand::Undo).display;
    assert_eq!(listed(&told), pairs(&[("total", "A1:A3")]));
    let told = state.handle_command(TrameCommand::Redo).display;
    assert_eq!(listed(&told), pairs(&[("Rate", "B1"), ("total", "A1:A3")]));
    let told = state.handle_command(TrameCommand::InsertRowAbove).display;
    assert_eq!(listed(&told), pairs(&[("Rate", "B2"), ("total", "A2:A4")]));
    let told = state.handle_command(TrameCommand::RenameName {
        from: name("total"),
        to: name("Amount"),
    });
    assert_eq!(
        listed(&told.display),
        pairs(&[("Amount", "A2:A4"), ("Rate", "B2")])
    );
    let told = state.handle_command(TrameCommand::DeleteName { name: name("Rate") });
    assert_eq!(listed(&told.display), pairs(&[("Amount", "A2:A4")]));
}

/// `TRAME-412`: a name a peer defines, and a line a peer inserts above one,
/// reach the list of the reader.
#[test]
fn the_list_follows_a_peer() {
    let mut author = named(1);
    let mut reader = TrameState::with_peer(ambre_core::PeerId::new(2));
    let told = reader.apply_remote_snapshot(&author.export_snapshot());
    assert_eq!(listed(&told), pairs(&[("Rate", "B1"), ("total", "A1:A3")]));
    let sent = author.handle_command(TrameCommand::InsertRowAbove).update;
    let told = reader.apply_remote(&sent.expect("a delta"));
    assert_eq!(listed(&told), pairs(&[("Rate", "B2"), ("total", "A2:A4")]));
    let sent = author
        .handle_command(TrameCommand::DefineName {
            name: name("Tax"),
            reference: "C1".to_owned(),
        })
        .update;
    let told = reader.apply_remote(&sent.expect("a delta"));
    assert_eq!(listed(&told).len(), 3);
}

/// `TRAME-413`: going to a name selects its cells, on the sheet that holds
/// them, and the list names that sheet from another one.
#[test]
fn going_to_a_name_selects_its_cells_on_their_sheet() {
    let mut state = named(1);
    let first = state.active_sheet.clone();
    state.handle_command(TrameCommand::CreateSheet {
        name: SheetName::new("Other").expect("a name"),
    });
    let other = state
        .all_sheet_ids()
        .into_iter()
        .find(|id| *id != first)
        .expect("a second sheet");
    let told = state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: other.clone(),
    });
    let (_, reference) = listed(&told.display).pop().expect("two names");
    assert!(reference.ends_with("!A1:A3"), "{reference}");
    let went = state.handle_command(TrameCommand::GoTo(GoTo::Name(name("total"))));
    assert_eq!(state.active_sheet, first);
    assert!(went.update.is_none(), "it writes nothing");
    let selected = went.display.iter().find_map(|e| match e {
        TrameEvent::SelectRange { rect } => Some(*rect),
        _ => None,
    });
    assert_eq!(selected, Some(CellRect::spanning(at(0, 0), at(2, 0))));
}

/// `TRAME-413`: a name whose cells are all gone stays listed with no cells,
/// and going to it says so.
#[test]
fn going_to_a_broken_name_says_so() {
    let mut state = named(1);
    let told = state.delete_line(Pos::<Col>::new(1)).display;
    assert_eq!(listed(&told), pairs(&[("Rate", ""), ("total", "A1:A3")]));
    let went = state.handle_command(TrameCommand::GoTo(GoTo::Name(name("Rate"))));
    assert!(matches!(
        went.display[..],
        [TrameEvent::Error {
            refusal: TrameRefusal::NameBroken
        }]
    ));
}

/// `TRAME-414`: the count holds the formulas that use the name. It leaves
/// out a text that quotes it, a longer name, and a cell of a deleted row.
#[test]
fn the_count_holds_the_formulas_that_use_the_name() {
    let mut state = named(1);
    for (row, text) in [
        (4, "=SUM(total)"),
        (5, "=total*2+total"),
        (6, "total"),
        (7, "=\"total\""),
        (8, "=SUM(total)"),
    ] {
        state.enter_text(Pos::new(row), Pos::new(3), text.to_owned());
    }
    let uses = |state: &mut TrameState| {
        let told = state.handle_command(TrameCommand::CountNameUses {
            name: name("total"),
        });
        told.display.iter().find_map(|e| match e {
            TrameEvent::NameUses { formulas, .. } => Some(*formulas),
            _ => None,
        })
    };
    assert_eq!(uses(&mut state), Some(Count::<Formulas>::new(3)));
    state.delete_line(Pos::<Row>::new(8));
    assert_eq!(uses(&mut state), Some(Count::<Formulas>::new(2)));
}
