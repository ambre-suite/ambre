use super::*;
use crate::logic::test_support::at;

fn row(n: u32) -> Pos<Row> {
    Pos::new(n)
}

/// Rows 3 to 8, where 3, 5 and 6 go. Row 5 repeats row 4.
fn closing() -> Closing {
    let block = CellRect::spanning(at(3, 0), at(8, 1));
    let gone = [(3, 1), (5, 4), (6, 1)].map(|(gone, of)| Repeat {
        row: row(gone),
        of: row(of),
    });
    Closing::over(block, &gone)
}

/// `TRAME-456`: each row that stays moves up by the rows gone above it.
#[test]
fn a_row_moves_up_by_the_rows_gone_above_it() {
    let lands: Vec<_> = (2..10).map(|n| closing().landing(row(n))).collect();
    let at = |n| Some(row(n));
    assert_eq!(
        lands,
        [None, None, at(3), None, None, at(4), at(5), None],
        "rows 4, 7 and 8 stay"
    );
    assert_eq!(closing().joining(row(3)), at(1));
    assert_eq!(closing().joining(row(5)), at(3), "row 4 moved to row 3");
}

/// `TRAME-456`: a range gives up the rows that went, and keeps an end
/// outside the block.
#[test]
fn a_run_gives_up_the_rows_that_went() {
    let run = |a, b| {
        let run = closing().run(row(a), row(b));
        run.map(|(a, b)| (a.get(), b.get()))
    };
    assert_eq!(run(1, 8), Some((1, 5)));
    assert_eq!(run(1, 20), Some((1, 20)));
    assert_eq!(run(4, 7), Some((3, 4)));
    assert_eq!(run(1, 3), Some((1, 2)), "the last row of the run goes");
    assert_eq!(run(5, 6), None);
    assert_eq!(run(3, 3), None);
    assert_eq!(run(8, 12), Some((5, 12)));
}
