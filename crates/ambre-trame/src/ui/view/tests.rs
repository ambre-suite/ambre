use super::queue::PendingViewport;
use super::*;
use ambre_core::index::Pos;

/// `BUS-012`: two scroll requests inside one frame leave the queue as one,
/// the newer, and the slot is empty after the flush.
#[test]
fn two_scrolls_in_one_frame_flush_as_one_request() {
    let scroll = |version| TrameCommand::ScrollViewport {
        version,
        row_start: Pos::<Row>::ZERO,
        row_end: Pos::<Row>::new(10),
        col_start: Pos::<Col>::ZERO,
        col_end: Pos::<Col>::new(5),
    };
    let mut queue = ViewportQueue::default();
    queue.coalesce(scroll(ambre_core::Seq::nth(1)));
    queue.coalesce(scroll(ambre_core::Seq::nth(2)));
    assert!(
        matches!(
            queue.take().map(|p| p.command().clone()),
            Some(TrameCommand::ScrollViewport { version, .. })
                if version == ambre_core::Seq::nth(2)
        ),
        "the newer request wins"
    );
    assert!(queue.take().is_none(), "one send per frame");
}

/// `CHROME-023`: the grid announces the active cell by its reference and
/// its value, and says an empty cell is empty rather than nothing.
#[test]
fn the_active_cell_is_announced_by_reference_and_value() {
    let at = |row, col| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    assert_eq!(cell_announcement(at(1, 1), "42"), "B2, 42");
    assert_eq!(cell_announcement(at(0, 26), ""), "AA1, empty");
}

/// Only a text the user typed opens an edit session (`TRAME-UI-155`): a
/// collaborator's write under an untouched bar refreshes it and opens
/// nothing.
#[test]
fn only_a_typed_text_opens_an_edit_from_the_formula_bar() {
    let bar = |text: &str| FormulaBar {
        text: text.to_owned(),
        shown: "old".to_owned(),
        ..FormulaBar::default()
    };
    // The bar shows "old"; a peer rewrote the cell to "new".
    assert_eq!(bar("old").sync("new"), FormulaBarSync::Refresh);
    // The user typed a character.
    assert_eq!(bar("old5").sync("old"), FormulaBarSync::OpenSession);
    // The user typed while the peer wrote: the typing wins.
    assert_eq!(bar("old5").sync("new"), FormulaBarSync::OpenSession);
    assert_eq!(bar("old").sync("old"), FormulaBarSync::Idle);
}

/// The formula bar holds cell content, so its Debug form holds lengths.
#[test]
fn the_formula_bar_prints_lengths_alone() {
    let bar = FormulaBar {
        reference: "Payroll!A1".to_owned(),
        text: "=salary".to_owned(),
        shown: "salary".to_owned(),
        ..FormulaBar::default()
    };
    let printed = format!("{bar:?}");
    assert!(!printed.contains("Payroll"), "{printed}");
    assert!(!printed.contains("salary"), "{printed}");
    assert!(printed.contains("text_chars: 7"), "{printed}");
}

fn scroll_cmd(version: u64) -> TrameCommand {
    TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(version),
        row_start: Pos::<Row>::ZERO,
        row_end: Pos::<Row>::ZERO,
        col_start: Pos::<Col>::ZERO,
        col_end: Pos::<Col>::ZERO,
    }
}

/// Many request sources in one frame leave one request: the newest wins, and
/// one drain sends exactly one (`TRAME-UI-025`).
#[test]
fn the_viewport_queue_coalesces_to_one_request() {
    let mut q = ViewportQueue::default();
    assert!(q.take().is_none(), "an empty queue sends nothing");
    q.coalesce(scroll_cmd(1));
    q.coalesce(scroll_cmd(2));
    let sent = q.take().expect("one pending request");
    assert!(
        matches!(
            sent.command(),
            TrameCommand::ScrollViewport { version, .. }
                if *version == ambre_core::Seq::nth(2)
        ),
        "the newest request wins"
    );
    assert!(q.take().is_none(), "one drain sends exactly one request");
}

/// A request the queue dropped is re-offered, never doubled (`BUS-024`).
#[test]
fn a_dropped_request_is_re_offered_not_doubled() {
    let mut q = ViewportQueue::default();
    q.coalesce(scroll_cmd(3));
    let sent = q.take().expect("pending");
    q.re_offer(sent);
    let again = q.take().expect("re-offered");
    assert!(matches!(
        again.command(),
        TrameCommand::ScrollViewport { version, .. }
            if *version == ambre_core::Seq::nth(3)
    ));
    assert!(q.take().is_none());
}

/// A request over `rows` and `cols` under `version`.
fn cells_cmd(version: u64, rows: (u32, u32), cols: (u32, u32)) -> TrameCommand {
    TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(version),
        row_start: Pos::<Row>::new(rows.0),
        row_end: Pos::<Row>::new(rows.1),
        col_start: Pos::<Col>::new(cols.0),
        col_end: Pos::<Col>::new(cols.1),
    }
}

/// A pending request for the whole window covers a ranged one, which the
/// slot then drops (`TRAME-UI-184`).
#[test]
fn a_pending_window_request_covers_a_ranged_one() {
    let mut q = ViewportQueue::default();
    q.coalesce(scroll_cmd(4));
    q.coalesce_cells(cells_cmd(5, (2, 3), (1, 1)));
    let sent = q.take().expect("pending");
    assert!(matches!(sent, PendingViewport::Window(_)), "{sent:?}");
    assert!(matches!(
        sent.command(),
        TrameCommand::ScrollViewport { version, .. } if *version == ambre_core::Seq::nth(4)
    ));
}

/// Two ranged requests leave one, over both and under the newer version,
/// and a request for the whole window replaces them (`TRAME-UI-184`).
#[test]
fn two_ranged_requests_flush_as_one_over_both() {
    let mut q = ViewportQueue::default();
    q.coalesce_cells(cells_cmd(5, (2, 3), (1, 1)));
    q.coalesce_cells(cells_cmd(6, (7, 8), (0, 0)));
    assert_eq!(
        q.take().map(|p| format!("{:?}", p.command())),
        Some(format!("{:?}", cells_cmd(6, (2, 8), (0, 1))))
    );
    q.coalesce_cells(cells_cmd(7, (2, 3), (1, 1)));
    q.coalesce(scroll_cmd(8));
    assert!(matches!(q.take(), Some(PendingViewport::Window(_))));
}
