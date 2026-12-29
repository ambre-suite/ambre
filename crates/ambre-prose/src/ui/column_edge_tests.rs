//! The drag of a column edge, as a host drives it: each input is the one the
//! canvas hands to the page.

use super::*;
use crate::logic::ProseState;
use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of};
use crate::message::DocChar;
use crate::ui::annotate::PageCursor;
use crate::ui::input::{ProseInput, ProseKey};
use loro::TreeID;

/// One centimetre, in points.
const CENTIMETRE: f32 = 28.346;

/// A table of two rows and two columns of 72 points, laid out and in view.
struct Board {
    logic: ProseState,
    ui: ProseUiState,
    table: TreeID,
}

impl Board {
    fn new() -> Self {
        let (mut logic, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
        logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
        let mut board = Self { logic, ui, table };
        board.lay();
        board
    }

    fn lay(&mut self) {
        self.ui.apply_layout(self.logic.shaped_layout());
    }

    /// The canvas point on edge `edge` of the table, inside its first row.
    fn edge(&self, edge: u32) -> Point<Px<View>> {
        let cell = block_id(first_block_of(
            &self.logic,
            cell_at(&self.logic, self.table, 0, 0),
        ));
        let (top, _) = self
            .ui
            .flow_span(
                cell,
                Pos::<DocChar>::ZERO,
                crate::logic::layout::run::Affinity::Downstream,
            )
            .expect("the first cell is laid out");
        let ui = &self.ui;
        let x = ui.shaped.layout.first_part.sheet.margin_left
            + ui.shaped.tables[&self.table].col_x[Pos::<Col>::new(edge)];
        let scale = ui.viewport.scale();
        Point::new(
            ui.column.left(&ui.viewport) + Px::<View>::new(x.get() * scale),
            Px::<View>::new((top - ui.viewport.scroll_y).get() * scale + 2.0),
        )
    }

    /// Hand `input` to the page and the commands it sends to the document.
    /// Answers how many wrote a width.
    fn hand(&mut self, input: ProseInput) -> usize {
        let mut sent = Vec::new();
        let _ = self.ui.handle_input(&input, &mut |command| {
            sent.push(command);
            SendResult::Sent
        });
        let resizes = sent
            .iter()
            .filter(|sent| matches!(sent, ProseCommand::ResizeTableCol { .. }))
            .count();
        for command in sent {
            let _ = self.logic.handle_command(command);
        }
        self.lay();
        resizes
    }

    fn press(&mut self, at: Point<Px<View>>) -> usize {
        self.hand(ProseInput::Press {
            at,
            mods: ambre_commands::ModifierKeys::NONE,
            now: ambre_core::Instant::<ambre_core::PageLoad>::new(0.0),
        })
    }

    /// Move the pointer to `points` right of `from`.
    fn drag(&mut self, from: Point<Px<View>>, points: f32) -> usize {
        let by = PrintLength::<Pt>::new(points).to_doc_px().get() * self.ui.viewport.scale();
        self.hand(ProseInput::Drag {
            at: Point::new(from.x + Px::<View>::new(by), from.y),
        })
    }

    /// Press edge `edge`, drag it by `points` and release it.
    fn pull(&mut self, edge: u32, points: f32) -> usize {
        let from = self.edge(edge);
        self.press(from) + self.drag(from, points) + self.hand(ProseInput::Release)
    }

    /// The stored widths, in tenths of a point.
    fn widths(&self) -> Vec<i32> {
        let widths = self.logic.column_widths(&self.table).into_iter();
        widths.map(|w| (w.get() * 10.0).round() as i32).collect()
    }
}

/// `PROSE-UI-580`, `PROSE-UI-669`: the drag writes nothing, and the release
/// writes once. The next column gives the width. A press with no drag writes
/// nothing, and moves no caret.
#[test]
fn the_release_of_a_drag_sets_the_width_of_the_column() {
    let mut board = Board::new();
    let from = board.edge(1);
    let caret = board.ui.caret_span();
    assert_eq!(board.press(from), 0);
    assert_eq!(board.drag(from, 10.0), 0);
    assert_eq!(board.drag(from, 20.0), 0);
    assert_eq!(board.widths(), [720, 720], "nothing before the release");
    assert_eq!(board.hand(ProseInput::Release), 1);
    assert_eq!(board.widths(), [920, 520]);
    assert_eq!(board.pull(1, 0.0), 0);
    assert_eq!(board.ui.caret_span(), caret);
}

/// `PROSE-UI-580`: the edge at the end of the table changes its last column,
/// and the table with it. In a centred table both sides move, so the edge
/// follows the pointer and the column takes twice the distance. A table at the
/// right margin has no such edge.
#[test]
fn the_edge_at_the_end_of_a_table_changes_its_width() {
    for (place, widths) in [
        (TablePlace::Left, [720, 820]),
        (TablePlace::Centre, [720, 920]),
        (TablePlace::Right, [720, 720]),
    ] {
        let mut board = Board::new();
        let table_id = block_id(board.table);
        let _ = board
            .logic
            .handle_command(ProseCommand::SetTablePlace { table_id, place });
        board.lay();
        board.pull(2, 10.0);
        assert_eq!(board.widths(), widths, "{place:?}");
    }
}

/// `PROSE-UI-671`: a drag stops at one centimetre on both columns, and at the
/// width of the text for the table.
#[test]
fn a_drag_stops_at_the_narrowest_column_and_at_the_margin() {
    let least = (CENTIMETRE * 10.0).round() as i32;
    let mut board = Board::new();
    board.pull(1, -500.0);
    assert_eq!(board.widths(), [least, 1440 - least]);
    board.pull(1, 500.0);
    assert_eq!(board.widths(), [1440 - least, least]);
    board.pull(2, 2000.0);
    let text = board.logic.text_column(&board.table).get() * 10.0;
    let whole: i32 = board.widths().iter().sum();
    assert!((whole as f32 - text).abs() <= 1.0, "{whole} against {text}");
}

/// `PROSE-UI-672`: a user who only reads takes no edge.
#[test]
fn a_reader_takes_no_edge() {
    let mut board = Board::new();
    board.ui.band.access = ReadsOnly::Reads;
    let at = board.edge(1);
    assert_eq!(board.ui.page_cursor(Some(at)), PageCursor::Text);
    assert_eq!(board.pull(1, 20.0), 0);
    assert_eq!(board.widths(), [720, 720]);
}

/// `PROSE-UI-673`: Escape ends the drag, and the column keeps its width.
#[test]
fn escape_leaves_the_width_as_it_was() {
    let mut board = Board::new();
    let from = board.edge(1);
    board.press(from);
    board.drag(from, 20.0);
    board.hand(ProseInput::Key {
        key: ProseKey::Escape,
        mods: ambre_commands::ModifierKeys::NONE,
    });
    assert_eq!(board.ui.column_tip(), None);
    assert_eq!(board.hand(ProseInput::Release), 0);
    assert_eq!(board.widths(), [720, 720]);
}

/// `PROSE-UI-674`: a finger on the edge writes in the cell. It takes no edge.
#[test]
fn a_finger_takes_no_edge() {
    let mut board = Board::new();
    let at = board.edge(1);
    board.hand(ProseInput::Tap {
        at,
        now: ambre_core::Instant::<ambre_core::PageLoad>::new(0.0),
    });
    assert_eq!(board.ui.column_tip(), None);
}

/// `PROSE-UI-675`: the pointer changes where a press takes the edge, and
/// nowhere else.
#[test]
fn the_pointer_shows_where_a_press_takes_an_edge() {
    let board = Board::new();
    let at = board.edge(1);
    let cursor = |by: f32| {
        let at = Point::new(at.x + Px::<View>::new(by), at.y);
        board.ui.page_cursor(Some(at))
    };
    assert_eq!(cursor(-3.0), PageCursor::ColumnEdge);
    assert_eq!(cursor(3.0), PageCursor::ColumnEdge);
    assert_eq!(cursor(-8.0), PageCursor::Text);
    assert_eq!(cursor(8.0), PageCursor::Text);
}

/// A peer changes the column during the drag: the bounds of the drag no
/// longer hold, so it ends and writes nothing.
#[test]
fn a_width_a_peer_changes_ends_the_drag() {
    let mut board = Board::new();
    let from = board.edge(1);
    board.press(from);
    board.drag(from, 20.0);
    let _ = board.logic.handle_command(ProseCommand::ResizeTableCol {
        table_id: block_id(board.table),
        col_index: Pos::<Col>::ZERO,
        width: PrintLength::<Pt>::new(50.0),
    });
    board.lay();
    assert_eq!(board.hand(ProseInput::Release), 0);
    assert_eq!(board.widths(), [500, 940]);
}
