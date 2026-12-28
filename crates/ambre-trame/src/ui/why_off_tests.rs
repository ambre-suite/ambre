//! Why a command of the sheet is off, one selection at a time.

use super::*;

fn why(place: Place, id: StaticKey<Commands>) -> Option<&'static str> {
    place.why_off(id).map(|why| why.en)
}

/// A selection of `rows` by `cols` cells.
fn cells(rows: u32, cols: u32) -> Place {
    Place {
        rows: Len::new(rows),
        cols: Len::new(cols),
        sorted: Len::new(rows),
        ..Place::default()
    }
}

const MERGES: [StaticKey<Commands>; 3] = [c::MERGE, c::MERGE_ACROSS, c::MERGE_DOWN];
const SORTS: [StaticKey<Commands>; 2] = [c::SORT_RANGE_ASC, c::SORT_RANGE_DESC];

/// `TRAME-UI-342`: a merge asks for cells it can join. A band stays on, since
/// the engine alone knows the cells it holds.
#[test]
fn a_merge_asks_for_two_cells() {
    let two = "Select two cells or more first";
    let columns = "Select cells of two columns or more first";
    let rows = "Select cells of two rows or more first";
    let cases = [
        (cells(1, 1), [Some(two), Some(columns), Some(rows)]),
        (cells(1, 2), [None, None, Some(rows)]),
        (cells(2, 1), [None, Some(columns), None]),
        (cells(2, 2), [None; 3]),
    ];
    for (place, whys) in cases {
        assert_eq!(MERGES.map(|id| why(place, id)), whys, "{place:?}");
    }
    for kind in [SelKind::Cols, SelKind::Rows] {
        let band = Place {
            kind,
            ..cells(1, 1)
        };
        assert_eq!(MERGES.map(|id| why(band, id)), [None; 3], "{kind:?}");
    }
}

/// `TRAME-UI-342`: the split asks for a merged cell. A range may hold a merge
/// out of view, so it stays on.
#[test]
fn a_split_asks_for_a_merged_cell() {
    let merged = Place {
        merged: Merge::Merged,
        ..Place::default()
    };
    assert_eq!(
        why(Place::default(), c::UNMERGE),
        Some("Select a merged cell first")
    );
    assert_eq!(why(merged, c::UNMERGE), None);
    assert_eq!(why(cells(1, 2), c::UNMERGE), None);
}

/// `TRAME-UI-343`: a sort of the selection asks for two rows, over cells and
/// over a row alone. A column holds many.
#[test]
fn a_sort_asks_for_two_rows() {
    let asks = Some("Select cells of two rows or more first");
    let row = Place {
        kind: SelKind::Rows,
        ..cells(1, 5)
    };
    let column = Place {
        kind: SelKind::Cols,
        ..cells(1, 1)
    };
    for (place, expected) in [
        (cells(1, 3), asks),
        (row, asks),
        (column, None),
        (cells(2, 1), None),
    ] {
        assert_eq!(SORTS.map(|id| why(place, id)), [expected; 2], "{place:?}");
    }
}

/// `TRAME-UI-344`: a command that undoes a state of the cell or of the sheet
/// asks for that state.
#[test]
fn a_command_that_takes_off_asks_for_what_it_takes() {
    let bare = Place::default();
    assert_eq!(why(bare, c::OPEN_LINK), Some("The cell holds no link"));
    assert_eq!(why(bare, c::REMOVE_LINK), Some("The cell holds no link"));
    assert_eq!(why(bare, c::UNFREEZE), Some("No row or column is frozen"));
    assert_eq!(why(bare, c::CLEAR_FILTER), Some("The sheet has no filter"));
    let links = |link| {
        let place = Place { link, ..bare };
        [c::OPEN_LINK, c::REMOVE_LINK].map(|id| why(place, id))
    };
    let typed = "The link of the cell is its text";
    assert_eq!(links(MenuLink::Shown), [None, Some(typed)]);
    assert_eq!(links(MenuLink::Stored), [None; 2]);
    let closed = "The link of the cell opens no page";
    assert_eq!(links(MenuLink::Unopenable), [Some(closed), None]);
    let frozen = FrozenPane {
        rows: Len::ONE,
        ..FrozenPane::NONE
    };
    let held = Place {
        frozen,
        filter: SheetFilter::Filtered,
        ..bare
    };
    assert_eq!(why(held, c::UNFREEZE), None);
    assert_eq!(why(held, c::CLEAR_FILTER), None);
}

/// `TRAME-UI-344`: a command of a chart waits for one, and the step to the
/// next chart for another.
#[test]
fn a_chart_command_asks_for_a_chart() {
    let on = |charts, id| {
        Place {
            charts,
            ..Place::default()
        }
        .why_off(id)
    };
    let orders = [c::CHART_FRONT, c::CHART_BACK];
    for id in [c::DUPLICATE_CHART, c::DELETE_CHART]
        .into_iter()
        .chain(orders)
    {
        assert_eq!(on(Charts::None, id), Some(NO_CHART));
        assert_eq!(on(Charts::Loose, id), Some(NO_SELECTED_CHART));
        assert_eq!(on(Charts::Selected, id), None);
    }
    assert_eq!(on(Charts::Lone, c::DELETE_CHART), None);
    for id in orders.into_iter().chain([c::NEXT_CHART]) {
        assert_eq!(on(Charts::Lone, id), Some(NO_OTHER_CHART));
    }
    assert_eq!(on(Charts::None, c::NEXT_CHART), Some(NO_CHART));
    assert_eq!(on(Charts::Loose, c::NEXT_CHART), None);
    assert_eq!(on(Charts::Selected, c::NEXT_CHART), None);
}
