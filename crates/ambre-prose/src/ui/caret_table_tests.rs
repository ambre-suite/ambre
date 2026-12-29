//! The caret walked through a table with the keys, as a host drives it
//! (`features/ambre-spec-prose-selection.md section 2`, moving through a
//! table).

use ambre_commands::{Key, ModifierKeys};
use ambre_core::index::{Len, Pos};
use ambre_core::{Px, View};
use loro::TreeID;

use crate::logic::ProseState;
use crate::logic::outcome::{block_id, tree_id};
use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
use crate::message::{BlockId, BlockInit, DocChar, ProseCommand};
use crate::ui::caret::Direction;
use crate::ui::input::{ProseInput, ProseKey};
use crate::ui::state::{ProseUiState, SendResult};
use crate::ui::tests::append;

/// A page holding paragraphs, then a table, then paragraphs, laid out and in
/// view.
struct Page {
    logic: ProseState,
    ui: ProseUiState,
    table: TreeID,
    /// What the page sent and the Logic side did not take yet.
    outbox: Vec<ProseCommand>,
}

impl Page {
    /// `before` paragraphs, a table of `rows` by `cols`, then `after`
    /// paragraphs. The document's own first paragraph stays first, empty.
    fn new(before: &[&str], rows: u32, cols: u32, after: &[&str]) -> Self {
        let mut logic =
            ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
        logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
        for text in before {
            append(&mut logic, BlockInit::Paragraph, text);
        }
        let last = *logic.root_blocks().last().expect("a root block");
        logic.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id: Some(last),
            rows: Len::<ambre_bus::app::grid::Row>::new(rows),
            cols: Len::<ambre_bus::app::grid::Col>::new(cols),
        });
        for text in after {
            append(&mut logic, BlockInit::Paragraph, text);
        }
        let table = the_table(&logic);
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
        let mut page = Self {
            logic,
            ui,
            table,
            outbox: Vec::new(),
        };
        page.lay();
        page
    }

    fn lay(&mut self) {
        if let Some(event) = self.logic.layout_event() {
            self.ui.apply_event(&event);
        }
    }

    /// The root paragraphs, the empty one the document opens on left out.
    fn paragraphs(&self) -> Vec<BlockId> {
        let table = block_id(self.table);
        self.logic
            .root_blocks()
            .into_iter()
            .skip(1)
            .filter(|block| *block != table)
            .collect()
    }

    /// The first text block of the cell at `row` and `col`.
    fn cell(&self, row: usize, col: usize) -> BlockId {
        block_id(first_block_of(
            &self.logic,
            cell_at(&self.logic, self.table, row, col),
        ))
    }

    /// Write `text` into a text block, then lay the page out again.
    fn write(&mut self, block: BlockId, text: &str) {
        self.logic.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
        self.lay();
    }

    /// Add a paragraph holding `text` after `block`, inside the same cell.
    fn add_in_cell(&mut self, row: usize, col: usize, after: BlockId, text: &str) -> BlockId {
        let cell = block_id(cell_at(&self.logic, self.table, row, col));
        self.logic.handle_command(ProseCommand::InsertBlock {
            parent_id: Some(cell),
            after_id: Some(after),
            init: BlockInit::Paragraph,
            style_id: None,
        });
        let added = crate::logic::document::children_of(
            &crate::logic::document::blocks(self.logic.document()),
            Some(tree_id(cell)),
        )
        .into_iter()
        .map(block_id)
        .find(|block| *block != after && self.logic.text_of(block).as_deref() == Some(""))
        .expect("the paragraph was added in the cell");
        self.write(added, text);
        added
    }

    /// Put the caret down as a press does, which ends a run of vertical
    /// moves.
    fn put(&mut self, block: BlockId, offset: u32) {
        self.ui.set_caret((block, Pos::<DocChar>::new(offset)));
    }

    fn go(&mut self, direction: Direction) -> (BlockId, Pos<DocChar>) {
        let (key, mods) = key_of(direction);
        self.press_key(key, mods);
        self.at()
    }

    /// Press `key` with `mods`, as the host reads it.
    fn press_key(&mut self, key: Key, mods: ambre_core::Flags<ModifierKeys>) {
        let read = ProseKey::from_key(key, mods).expect("the page reads the key");
        self.input(&ProseInput::Key { key: read, mods });
    }

    fn at(&self) -> (BlockId, Pos<DocChar>) {
        let caret = self.ui.cursor.expect("a caret");
        (caret.block_id, caret.offset)
    }

    /// Press Tab with `mods`, as the host reads it, and keep what the page
    /// sends besides its sync.
    fn tab(&mut self, mods: ambre_core::Flags<ModifierKeys>) -> (bool, Vec<ProseCommand>) {
        let mut sent = Vec::new();
        let read = ProseKey::from_key(Key::Tab, mods).expect("the page reads Tab");
        let consumed = self
            .ui
            .handle_input(&ProseInput::Key { key: read, mods }, &mut |command| {
                if !matches!(command, ProseCommand::Sync { .. }) {
                    sent.push(command);
                }
                SendResult::Sent
            });
        (consumed.is_yes(), sent)
    }
}

impl Page {
    /// Press Tab or Shift with Tab, and let the Logic side answer until
    /// nothing is held. The layout comes after the answers, as it may.
    fn step(&mut self, mods: ambre_core::Flags<ModifierKeys>) {
        self.press_tab(mods);
        self.answer();
        self.lay();
    }

    fn press_tab(&mut self, mods: ambre_core::Flags<ModifierKeys>) {
        self.press_key(Key::Tab, mods);
    }

    fn input(&mut self, input: &ProseInput) {
        let outbox = &mut self.outbox;
        let _ = self.ui.handle_input(input, &mut |command| {
            outbox.push(command);
            SendResult::Sent
        });
    }

    fn answer(&mut self) {
        while !self.outbox.is_empty() {
            for command in std::mem::take(&mut self.outbox) {
                for event in &self.logic.handle_view_command(command).display {
                    self.ui.apply_event(event);
                }
            }
            let outbox = &mut self.outbox;
            let _ = self.ui.replay(&mut |command| {
                outbox.push(command);
                SendResult::Sent
            });
        }
    }

    /// The selection the view holds, or the caret twice.
    fn held(&self) -> ((BlockId, u32), (BlockId, u32)) {
        let caret = self.ui.cursor.expect("a caret");
        let focus = (caret.block_id, caret.offset);
        let anchor = caret.anchor.unwrap_or(focus);
        ((anchor.0, anchor.1.get()), (focus.0, focus.1.get()))
    }

    fn rows(&self) -> usize {
        crate::logic::document::children_of(
            &crate::logic::document::blocks(self.logic.document()),
            Some(self.table),
        )
        .len()
    }
}

/// The key that moves the caret `direction`, with what is held with it.
fn key_of(direction: Direction) -> (Key, ambre_core::Flags<ModifierKeys>) {
    let (none, primary) = (ModifierKeys::NONE, ModifierKeys::PRIMARY);
    match direction {
        Direction::Left => (Key::ArrowLeft, none),
        Direction::Right => (Key::ArrowRight, none),
        Direction::WordLeft => (Key::ArrowLeft, primary),
        Direction::WordRight => (Key::ArrowRight, primary),
        Direction::Up => (Key::ArrowUp, none),
        Direction::Down => (Key::ArrowDown, none),
        Direction::PageUp => (Key::PageUp, none),
        Direction::PageDown => (Key::PageDown, none),
        Direction::LineStart => (Key::Home, none),
        Direction::LineEnd => (Key::End, none),
        Direction::DocStart => (Key::Home, primary),
        Direction::DocEnd => (Key::End, primary),
    }
}

/// `PROSE-UI-422`: Down above a table lands in its first row, in the cell
/// under the column. Up below it lands in its last row.
#[test]
fn down_above_a_table_enters_its_first_row_under_the_column() {
    let mut page = Page::new(&["left", ""], 2, 2, &["below"]);
    let (left, empty) = (page.paragraphs()[0], page.paragraphs()[1]);
    let (a, b, c, d) = (
        page.cell(0, 0),
        page.cell(0, 1),
        page.cell(1, 0),
        page.cell(1, 1),
    );
    page.write(a, "a");
    page.write(b, "b");
    page.write(c, "c");
    page.write(d, "d");
    let below = page.paragraphs()[2];
    page.put(empty, 0);
    assert_eq!(page.go(Direction::Down).0, a, "the column at the left edge");
    // A column on the right half of the page lands in the right column.
    page.write(left, &"x".repeat(60));
    page.put(left, 60);
    assert_eq!(page.go(Direction::Down).0, empty);
    assert_eq!(
        page.go(Direction::Down).0,
        b,
        "the kept column is the right one"
    );
    page.put(below, 0);
    assert_eq!(
        page.go(Direction::Up).0,
        c,
        "Up from below lands in the last row"
    );
}

/// `PROSE-UI-423`: inside a cell, Up and Down walk the lines of every block
/// the cell holds. They then reach the cell below, and the column holds.
#[test]
fn down_in_a_cell_walks_its_blocks_then_the_cell_below() {
    let mut page = Page::new(&["above"], 2, 2, &["below"]);
    let (a, b, d) = (page.cell(0, 0), page.cell(0, 1), page.cell(1, 1));
    page.write(a, "a");
    page.write(b, "first");
    let second = page.add_in_cell(0, 1, b, "second");
    page.write(d, "last cell");
    page.put(b, 2);
    assert_eq!(
        page.go(Direction::Down).0,
        second,
        "the next block of the cell"
    );
    assert_eq!(
        page.go(Direction::Down).0,
        d,
        "then the cell below, same column"
    );
    assert_eq!(
        page.go(Direction::Up).0,
        second,
        "Up walks back through the cell"
    );
    assert_eq!(page.go(Direction::Up).0, b);
    assert_eq!(
        page.at().1,
        Pos::<DocChar>::new(2),
        "the column held all along"
    );
}

/// `PROSE-UI-424`: Down from the last row leaves the table for the text
/// below it, and Up from the first row for the text above it.
#[test]
fn down_from_the_last_row_leaves_the_table() {
    let mut page = Page::new(&["above"], 2, 1, &["below"]);
    let (above, below) = (page.paragraphs()[0], page.paragraphs()[1]);
    let (first, last) = (page.cell(0, 0), page.cell(1, 0));
    page.put(last, 0);
    assert_eq!(page.go(Direction::Down).0, below);
    page.put(first, 0);
    assert_eq!(page.go(Direction::Up).0, above);
}

/// `PROSE-UI-423`: a merged region is one stop. Down from it lands in the
/// row past its last, and a region under the column is entered once.
#[test]
fn a_merged_region_is_one_stop_for_up_and_down() {
    let mut page = Page::new(&["above"], 3, 2, &["below"]);
    let corner = |row, col| {
        ambre_bus::app::grid::CellPos::new(
            Pos::<ambre_bus::app::grid::Row>::new(row),
            Pos::<ambre_bus::app::grid::Col>::new(col),
        )
    };
    page.logic.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(page.table),
        start: corner(0, 0),
        end: corner(1, 0),
        mode: crate::message::MergeMode::All,
    });
    page.lay();
    let (region, right_top, bottom) = (page.cell(0, 0), page.cell(1, 1), page.cell(2, 0));
    page.put(region, 0);
    assert_eq!(
        page.go(Direction::Down).0,
        bottom,
        "past both rows the region spans"
    );
    assert_eq!(page.go(Direction::Up).0, region, "the region, entered once");
    page.put(right_top, 0);
    assert_eq!(page.go(Direction::Up).0, page.cell(0, 1));
}

/// `PROSE-UI-416`: Left and Right walk the text in reading order. The end of
/// a cell steps into the next cell, an empty one included. The last cell
/// steps out to the text after the table.
#[test]
fn left_and_right_walk_the_cells_in_reading_order() {
    let mut page = Page::new(&["above"], 2, 2, &["below"]);
    let (above, below) = (page.paragraphs()[0], page.paragraphs()[1]);
    let (a, b, c, d) = (
        page.cell(0, 0),
        page.cell(0, 1),
        page.cell(1, 0),
        page.cell(1, 1),
    );
    page.write(a, "a");
    page.write(d, "d");
    page.put(above, 5);
    assert_eq!(page.go(Direction::Right), (a, Pos::<DocChar>::ZERO));
    assert_eq!(page.go(Direction::Right), (a, Pos::<DocChar>::new(1)));
    assert_eq!(
        page.go(Direction::Right),
        (b, Pos::<DocChar>::ZERO),
        "an empty cell"
    );
    assert_eq!(
        page.go(Direction::Right),
        (c, Pos::<DocChar>::ZERO),
        "the next row"
    );
    assert_eq!(page.go(Direction::Right), (d, Pos::<DocChar>::ZERO));
    page.go(Direction::Right);
    assert_eq!(page.go(Direction::Right), (below, Pos::<DocChar>::ZERO));
    assert_eq!(page.go(Direction::Left), (d, Pos::<DocChar>::new(1)));
    page.put(a, 0);
    assert_eq!(page.go(Direction::Left), (above, Pos::<DocChar>::new(5)));
}

/// `PROSE-UI-417`: a table that ends the document holds the caret at its
/// edge. The end of the document is its last cell, and Down stays there.
#[test]
fn a_table_at_the_end_of_the_document_holds_the_caret() {
    let mut page = Page::new(&["above"], 2, 2, &[]);
    let above = page.paragraphs()[0];
    let last = page.cell(1, 1);
    page.write(last, "end");
    page.put(above, 0);
    assert_eq!(page.go(Direction::DocEnd), (last, Pos::<DocChar>::new(3)));
    page.put(last, 0);
    assert_eq!(page.go(Direction::Down), (last, Pos::<DocChar>::new(3)));
    assert_eq!(page.go(Direction::Right), (last, Pos::<DocChar>::new(3)));
}

/// `PROSE-UI-418`: Shift with Down from above a table extends into the
/// table, and the selection reads its ends in reading order.
#[test]
fn shift_down_into_a_table_extends_in_reading_order() {
    let mut page = Page::new(&["above"], 2, 2, &[]);
    let above = page.paragraphs()[0];
    let a = page.cell(0, 0);
    page.write(a, "cell");
    page.put(above, 2);
    page.press_key(Key::ArrowDown, ModifierKeys::SHIFT);
    let (start, end) = page.ui.selection().expect("a selection");
    assert_eq!(start, (above, Pos::<DocChar>::new(2)));
    assert_eq!(end.0, a);
    // Backwards, the same two ends read in the same order.
    page.put(a, 2);
    page.press_key(Key::ArrowUp, ModifierKeys::SHIFT);
    let (start, end) = page.ui.selection().expect("a selection");
    assert_eq!((start.0, end), (above, (a, Pos::<DocChar>::new(2))));
}

/// `PROSE-UI-419`: a walk down a table cut across pages keeps the caret on
/// screen. Every cell the caret lands in has a span inside the window.
#[test]
fn a_walk_down_a_table_cut_across_pages_keeps_the_caret_on_screen() {
    let mut page = Page::new(&["above"], 60, 1, &["below"]);
    let below = page.paragraphs()[1];
    let placed = page
        .ui
        .block_layout(block_id(page.table))
        .expect("the table is laid");
    assert!(
        placed.page_span().len() > Len::<crate::message::Page>::ONE,
        "a cut table"
    );
    page.put(page.paragraphs()[0], 0);
    for _ in 0..60 {
        let (block, _) = page.go(Direction::Down);
        assert!(page.ui.shaped.cell_at(&tree_id(block)).is_some(), "a cell");
        let (top, bottom) = page.ui.caret_span().expect("the caret has a span");
        let scroll = page.ui.viewport.scroll_y;
        assert!(top >= scroll && bottom <= scroll + page.ui.viewport.visible_height());
        crate::ui::tests::follow(&mut page.ui, &mut page.logic);
    }
    assert_eq!(page.go(Direction::Down).0, below);
}

/// `PROSE-UI-420`: Page Down walks through a table, line by line, rather
/// than around it.
#[test]
fn page_down_walks_through_a_table() {
    let mut page = Page::new(&["above"], 3, 1, &["below"]);
    page.ui
        .resize(Px::<View>::new(1200.0), Px::<View>::new(60.0));
    page.put(page.paragraphs()[0], 0);
    let landed = page.go(Direction::PageDown).0;
    assert!(
        [page.cell(0, 0), page.cell(1, 0), page.cell(2, 0)].contains(&landed),
        "a window of a few lines ends inside the table"
    );
}

/// `PROSE-UI-159`: Home and End stay on the line of the cell the caret is
/// in.
#[test]
fn home_and_end_stay_on_the_line_of_a_cell() {
    let mut page = Page::new(&["above"], 1, 2, &["below"]);
    let b = page.cell(0, 1);
    page.write(b, "cell");
    page.put(b, 2);
    assert_eq!(page.go(Direction::LineEnd), (b, Pos::<DocChar>::new(4)));
    assert_eq!(page.go(Direction::LineStart), (b, Pos::<DocChar>::ZERO));
}

/// `PROSE-UI-421`: the arrow keys walk into, through and out of a table and
/// send no edit.
#[test]
fn a_walk_through_a_table_sends_no_edit() {
    use crate::ui::input::{ProseInput, ProseKey};
    let mut page = Page::new(&["above"], 2, 2, &["below"]);
    page.put(page.paragraphs()[0], 0);
    let keys = [
        ProseKey::Down,
        ProseKey::Right,
        ProseKey::Down,
        ProseKey::Down,
        ProseKey::Up,
        ProseKey::Left,
    ];
    let mut sent = Vec::new();
    for key in keys {
        let _ = page.ui.handle_input(
            &ProseInput::Key {
                key,
                mods: ambre_commands::ModifierKeys::NONE,
            },
            &mut |command| {
                sent.push(command);
                crate::ui::state::SendResult::Sent
            },
        );
    }
    assert!(page.ui.shaped.cell_at(&tree_id(page.at().0)).is_some());
    let edits: Vec<_> = sent
        .into_iter()
        .filter(|command| !matches!(command, ProseCommand::Sync { .. }))
        .collect();
    assert_eq!(edits, Vec::new());
}

/// A table of two by two under a paragraph, with the same text written in
/// the two cells of its second row.
fn two_cells_alike() -> (Page, BlockId, BlockId) {
    let mut page = Page::new(&["above"], 2, 2, &[]);
    let (left, right) = (page.cell(1, 0), page.cell(1, 1));
    page.write(left, "hello world");
    page.write(right, "hello world");
    (page, left, right)
}

/// The width of the first column on the canvas.
fn first_column(page: &Page) -> f32 {
    let shape = &page.ui.shaped.tables[&page.table];
    let edges = shape.col_x.as_slice();
    let (Some(a), Some(b)) = (edges.first(), edges.get(1)) else {
        panic!("the table has two columns");
    };
    (*b - *a).get() * page.ui.viewport.scale()
}

/// The top and the bottom of a caret on the canvas.
fn caret_on_canvas(page: &Page, block: BlockId, offset: u32) -> (f32, f32) {
    let (top, bottom) = page
        .ui
        .flow_span(
            block,
            Pos::<DocChar>::new(offset),
            crate::logic::layout::run::Affinity::Downstream,
        )
        .expect("the caret is laid out");
    let scale = page.ui.viewport.scale();
    let scroll = page.ui.viewport.scroll_y;
    (
        (top - scroll).get() * scale,
        (bottom - scroll).get() * scale,
    )
}

/// Select the first five characters of `block`.
fn select_hello(page: &mut Page, block: BlockId) {
    page.ui.cursor = Some(crate::message::CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::new(5),
        anchor: Some((block, Pos::<DocChar>::ZERO)),
    });
}

/// `PROSE-UI-476`: the format bar stands over a selection inside a cell.
/// Its anchor sits at the top of the selected line, and one column right
/// for the same text in the next cell.
#[test]
fn the_format_bar_stands_over_a_selection_in_a_cell() {
    let (mut page, left, right) = two_cells_alike();
    let spot = |block| {
        (
            (block, Pos::<DocChar>::ZERO),
            (block, Pos::<DocChar>::new(5)),
        )
    };
    let at_left = page
        .ui
        .selection_top(spot(left))
        .expect("an anchor in the left cell");
    let at_right = page
        .ui
        .selection_top(spot(right))
        .expect("an anchor in the right cell");
    let (top, _) = caret_on_canvas(&page, right, 0);
    assert!(
        (at_right.y.get() - top).abs() < 0.5,
        "{} against {top}",
        at_right.y.get()
    );
    assert!((at_right.x.get() - at_left.x.get() - first_column(&page)).abs() < 0.5);
    select_hello(&mut page, right);
    assert!(page.ui.selection_side().is_some());
}

/// `PROSE-UI-476`: the page menu a key opens stands past the end of the
/// selected text in a cell, at the top of its line.
#[test]
fn the_page_menu_stands_beside_a_selection_in_a_cell() {
    let (mut page, left, right) = two_cells_alike();
    select_hello(&mut page, left);
    let at_left = page
        .ui
        .selection_side()
        .expect("an anchor in the left cell");
    select_hello(&mut page, right);
    let at_right = page
        .ui
        .selection_side()
        .expect("an anchor in the right cell");
    let (top, _) = caret_on_canvas(&page, right, 0);
    assert!((at_right.y.get() - top).abs() < 0.5);
    assert!((at_right.x.get() - at_left.x.get() - first_column(&page)).abs() < 0.5);
}

/// `PROSE-UI-476`: the slash menu opens under the line of a cell that holds
/// its place, at the bottom of that line.
#[test]
fn the_slash_menu_opens_under_a_line_in_a_cell() {
    let (page, left, right) = two_cells_alike();
    let at_left = page.ui.under((left, Pos::<DocChar>::new(2))).expect("left");
    let at_right = page
        .ui
        .under((right, Pos::<DocChar>::new(2)))
        .expect("right");
    let (_, bottom) = caret_on_canvas(&page, right, 2);
    assert!((at_right.y.get() - bottom).abs() < 0.5);
    assert!((at_right.x.get() - at_left.x.get() - first_column(&page)).abs() < 0.5);
}

/// `PROSE-UI-659`: a comment anchored in a cell is brought into the
/// window by a press on its thread.
#[test]
fn a_press_on_a_thread_shows_its_cell() {
    let (mut page, _, right) = two_cells_alike();
    let comment_id = ambre_core::id::Id::<ambre_core::id::Comment>::mint();
    page.ui
        .apply_event(&crate::message::ProseEvent::CommentsUpdated {
            threads: vec![crate::message::CommentThread {
                comment_id,
                anchor_block: Some(right),
                anchor_start: Pos::<DocChar>::new(6),
                anchor_end: Pos::<DocChar>::new(11),
                orphaned: crate::message::AnchorState::Anchored,
                resolved: ambre_core::ThreadState::Open,
                resolver: None,
                replies: Vec::new(),
            }],
        });
    page.ui.viewport.height = Px::<View>::new(60.0);
    page.ui.viewport.scroll_y = Px::<ambre_core::Doc>::ZERO;
    let (before, _) = caret_on_canvas(&page, right, 6);
    assert!(before > 60.0, "the cell starts out of the window: {before}");
    let focus = crate::ui::annotate::AnnotationIntent::Focus { comment_id };
    let now = ambre_core::Instant::<ambre_core::Authored>::new(1);
    assert_eq!(page.ui.take_intent(focus, now), None);
    let (top, _) = caret_on_canvas(&page, right, 6);
    assert!((0.0..60.0).contains(&top), "the line is at {top}");
}

/// `PROSE-FEAT-429`: an arrow past the text of a cell puts the caret in the
/// next cell that way. Left from the start of a cell ends the cell before
/// it, and Up from its top line reaches the cell above.
#[test]
fn an_arrow_past_the_text_of_a_cell_lands_in_the_next_cell_that_way() {
    let mut page = Page::new(&["above"], 2, 2, &["below"]);
    let (a, b, d) = (page.cell(0, 0), page.cell(0, 1), page.cell(1, 1));
    page.write(a, "ab");
    page.write(b, "cd");
    page.write(d, "ef");
    page.put(b, 0);
    assert_eq!(page.go(Direction::Left), (a, Pos::<DocChar>::new(2)));
    page.put(a, 2);
    assert_eq!(page.go(Direction::Right), (b, Pos::<DocChar>::ZERO));
    page.put(d, 1);
    assert_eq!(page.go(Direction::Up).0, b, "the cell above");
    assert_eq!(page.go(Direction::Down).0, d, "the cell below");
}

/// `PROSE-FEAT-430`: Ctrl with Tab in a cell types a tab at the caret, as
/// Word binds it. Outside a cell the page hands the key back to the
/// browser and writes nothing.
#[test]
fn ctrl_tab_in_a_cell_types_a_tab_and_stays_the_browsers_elsewhere() {
    let mut page = Page::new(&["above"], 1, 2, &[]);
    let cell = page.cell(0, 0);
    page.write(cell, "ab");
    page.put(cell, 1);
    let (consumed, sent) = page.tab(ModifierKeys::PRIMARY);
    assert!(consumed, "the page keeps Ctrl+Tab in a cell");
    assert!(matches!(
        sent.as_slice(),
        [ProseCommand::InsertText { block_id, text, .. }] if *block_id == cell && text == "\t"
    ));
    page.put(page.paragraphs()[0], 1);
    let (consumed, sent) = page.tab(ModifierKeys::PRIMARY);
    assert!(!consumed, "the browser keeps Ctrl+Tab outside a cell");
    assert!(sent.is_empty());
}

/// `PROSE-UI-567`, `PROSE-UI-568`, `PROSE-UI-569`: Tab goes to the next cell
/// and Shift with Tab to the previous one, across the rows. The text of the
/// cell is selected, over every block it holds. Nothing is written.
#[test]
fn tab_steps_through_the_cells_and_selects_their_text() {
    let mut page = Page::new(&["above"], 2, 2, &["below"]);
    let (a, b, c) = (page.cell(0, 0), page.cell(0, 1), page.cell(1, 0));
    page.write(a, "one");
    page.write(b, "two");
    let more = page.add_in_cell(0, 1, b, "more");
    let before = page.logic.export_snapshot();
    page.put(a, 1);
    page.step(ModifierKeys::NONE);
    assert_eq!(page.held(), ((b, 0), (more, 4)));
    page.step(ModifierKeys::NONE);
    assert_eq!(page.held(), ((c, 0), (c, 0)), "an empty cell takes a caret");
    page.step(ModifierKeys::SHIFT);
    assert_eq!(page.held(), ((b, 0), (more, 4)));
    page.step(ModifierKeys::SHIFT);
    page.step(ModifierKeys::SHIFT);
    assert_eq!(page.held(), ((a, 0), (a, 3)), "the first cell keeps it");
    assert_eq!(page.logic.export_snapshot(), before);
}

/// `PROSE-UI-572`: Tab in the last cell adds a row and enters it. The keys
/// typed at once, before any layout, land in the new cells: a second Tab
/// steps on and types no tab.
#[test]
fn tab_past_the_last_cell_adds_a_row_and_the_next_keys_land_in_it() {
    let mut page = Page::new(&["above"], 1, 2, &["below"]);
    page.put(page.cell(0, 1), 0);
    page.press_tab(ModifierKeys::NONE);
    page.input(&ProseInput::Text("x".to_owned()));
    page.press_tab(ModifierKeys::NONE);
    page.input(&ProseInput::Text("y".to_owned()));
    page.answer();
    page.lay();
    assert_eq!(page.rows(), 2);
    let text = |page: &Page, row, col| page.logic.text_of(&page.cell(row, col));
    assert_eq!(text(&page, 1, 0).as_deref(), Some("x"));
    assert_eq!(text(&page, 1, 1).as_deref(), Some("y"));
    assert_eq!(text(&page, 0, 1).as_deref(), Some(""));
}

/// `PROSE-UI-368`: Tab in a list item inside a cell indents the item, and
/// the caret stays in its cell.
#[test]
fn tab_in_a_list_item_of_a_cell_indents_it() {
    let mut page = Page::new(&["above"], 1, 2, &[]);
    let first = page.cell(0, 0);
    page.write(first, "one");
    let second = page.add_in_cell(0, 0, first, "two");
    for block in [first, second] {
        page.logic.handle_command(ProseCommand::SetSelectionList {
            anchor: (block, Pos::<DocChar>::ZERO),
            focus: (block, Pos::<DocChar>::ZERO),
            edit: crate::message::ListEdit::On {
                style: crate::message::ListStyle::Bullet,
                marker: Some(ambre_prose_form::MarkerText::default()),
            },
        });
    }
    page.lay();
    page.put(second, 1);
    page.step(ModifierKeys::NONE);
    assert_eq!(page.at().0, second);
    let tree = crate::logic::document::blocks(page.logic.document());
    assert_eq!(
        tree.parent(tree_id(second)),
        Some(loro::TreeParentId::Node(tree_id(first)))
    );
}

/// `PROSE-FEAT-300`: while suggesting, Tab still steps between the cells, and
/// past the last one it adds no row.
#[test]
fn tab_past_the_last_cell_adds_no_row_while_suggesting() {
    let mut page = Page::new(&["above"], 1, 2, &[]);
    page.logic
        .set_user_id(ambre_core::id::Id::from_bytes([1; 16]));
    page.logic.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    let last = page.cell(0, 1);
    page.put(page.cell(0, 0), 0);
    page.step(ModifierKeys::NONE);
    assert_eq!(page.at().0, last);
    page.step(ModifierKeys::NONE);
    assert_eq!(page.at().0, last);
    assert_eq!(page.rows(), 1);
}
