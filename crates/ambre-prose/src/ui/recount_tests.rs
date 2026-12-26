use ambre_commands::ModifierKeys;
use ambre_core::index::{Len, Pos};
use ambre_core::{Px, View};

use super::*;
use crate::logic::ProseState;
use crate::logic::document::count::compute_word_count;
use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{cell_at, first_block_of, the_table, type_in};
use crate::message::{BlockId, BlockInit, CursorPosition, DocChar};
use crate::ui::input::{ProseInput, ProseKey};
use crate::ui::state::SendResult;
use crate::ui::tests::append;

/// One peer: its Logic side, its view and the clock of its frames.
struct Page {
    logic: ProseState,
    ui: ProseUiState,
    now: f64,
}

impl Page {
    fn new(logic: ProseState) -> Self {
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
        let mut page = Self {
            logic,
            ui,
            now: 0.0,
        };
        page.lay();
        page
    }

    fn lay(&mut self) {
        if let Some(event) = self.logic.layout_event() {
            self.ui.apply_event(&event);
        }
    }

    /// Select from `from` to `to`, each a block and an offset.
    fn select(&mut self, from: (BlockId, u32), to: (BlockId, u32)) {
        self.ui.cursor = Some(CursorPosition {
            block_id: to.0,
            offset: Pos::<DocChar>::new(to.1),
            anchor: Some((from.0, Pos::<DocChar>::new(from.1))),
        });
    }

    fn words(&self) -> Option<u32> {
        self.ui
            .selection_count()
            .map(|(_, count)| count.words.get())
    }

    /// One frame, `ms` after the last one: what it asks, unsent.
    fn frame(&mut self, ms: f64) -> Option<ProseCommand> {
        self.now += ms;
        self.ui.selection_query(Instant::<PageLoad>::new(self.now))
    }

    /// Hand a question to the Logic side, which answers it.
    fn answer(&mut self, command: ProseCommand) {
        for event in &self.logic.handle_view_command(command).display {
            self.ui.apply_event(event);
        }
    }

    /// Let the selection rest, and take the answer of the one question.
    fn rest(&mut self) {
        assert_eq!(self.frame(16.0), None, "the clock starts");
        let command = self.frame(SELECTION_REST.get()).expect("one question");
        self.ui.selection_asked();
        self.answer(command);
        assert_eq!(self.frame(1000.0), None, "asked once");
    }
}

fn fresh() -> ProseState {
    let mut logic = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
    logic
}

/// `CHROME-241`, `PROSE-FEAT-508`: the count of a selection longer than the
/// pages around the screen is the one of the document.
#[test]
fn a_selection_past_the_pages_in_view_counts_every_word() {
    let mut logic = fresh();
    for line in 0..600 {
        append(
            &mut logic,
            BlockInit::Paragraph,
            &format!("line {line}, more"),
        );
    }
    let mut page = Page::new(logic);
    page.ui
        .set_caret((page.logic.root_blocks()[1], Pos::<DocChar>::ZERO));
    let _ = page.ui.handle_input(
        &ProseInput::Key {
            key: ProseKey::SelectAll,
            mods: ModifierKeys::PRIMARY,
        },
        &mut |_| SendResult::Sent,
    );
    page.rest();
    let whole = compute_word_count(page.logic.document(), page.logic.roots());
    assert_eq!(whole.words.get(), 1800);
    assert_eq!(page.words(), Some(1800));
}

/// `CHROME-241`, `PROSE-FEAT-508`: a text selected in a cell has its count.
#[test]
fn a_selection_inside_a_cell_counts_its_words() {
    let mut logic = fresh();
    let first = logic.root_blocks()[0];
    logic.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(first),
        rows: Len::new(2),
        cols: Len::new(2),
    });
    let table = the_table(&logic);
    let cell = cell_at(&logic, table, 1, 1);
    type_in(&mut logic, cell, "three small words");
    let block = block_id(first_block_of(&logic, cell));
    let mut page = Page::new(logic);
    page.select((block, 0), (block, 11));
    page.rest();
    assert_eq!(page.words(), Some(2));
}

/// `PROSE-FEAT-509`, `PROSE-FEAT-516`, `PROSE-FEAT-520`: a selection of cells
/// is counted once it rests, and a screen reader hears its count.
#[test]
fn a_selection_of_cells_counts_its_rectangle() {
    ambre_commands::show_locale(ambre_commands::Locale::En);
    let mut logic = fresh();
    let first = logic.root_blocks()[0];
    logic.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(first),
        rows: Len::new(2),
        cols: Len::new(2),
    });
    let table = the_table(&logic);
    let (left, right) = (cell_at(&logic, table, 0, 0), cell_at(&logic, table, 0, 1));
    type_in(&mut logic, left, "one two");
    type_in(&mut logic, right, "three");
    let under = cell_at(&logic, table, 1, 0);
    type_in(&mut logic, under, "not this one");
    let block = |cell| block_id(first_block_of(&logic, cell));
    let (from, to) = (block(left), block(right));
    let mut page = Page::new(logic);
    page.select((from, 0), (to, 5));
    assert!(page.ui.cell_range().is_some(), "two cells are selected");
    assert_eq!(page.ui.selection_announcement(), None, "not counted yet");
    page.rest();
    assert_eq!(page.words(), Some(3));
    let said = page.ui.selection_announcement().map(|(_, said)| said);
    // The break between two paragraphs is a character (`PROSE-FEAT-120`).
    assert_eq!(said.as_deref(), Some("Selection: 3 words, 13 characters"));
}

/// Two paragraphs, the first selected from `from`.
fn two_lines() -> (Page, BlockId) {
    let mut logic = fresh();
    let block = append(&mut logic, BlockInit::Paragraph, "one two three four");
    append(&mut logic, BlockInit::Paragraph, "and more");
    (Page::new(logic), block)
}

/// `PROSE-FEAT-516`: a selection that grows at each frame asks nothing, a
/// drag held still asks nothing, and the release asks once.
#[test]
fn a_selection_that_moves_asks_nothing_until_it_rests() {
    let (mut page, block) = two_lines();
    page.ui.dragging = Some((block, Pos::<DocChar>::ZERO));
    for end in 1..12 {
        page.select((block, 0), (block, end));
        assert_eq!(page.frame(16.0), None, "a step of the drag");
        assert_eq!(page.words(), None);
    }
    assert_eq!(page.frame(2000.0), None, "the button is still down");
    page.ui.dragging = None;
    page.rest();
    assert_eq!(page.words(), Some(3));
    for end in 12..18 {
        page.select((block, 0), (block, end));
        assert_eq!(page.frame(30.0), None, "a repeat of Shift and an arrow");
    }
}

/// `PROSE-FEAT-516`: a question the full channel refused is asked again.
#[test]
fn a_question_the_channel_refused_is_asked_again() {
    let (mut page, block) = two_lines();
    page.select((block, 0), (block, 7));
    assert_eq!(page.frame(0.0), None);
    assert!(page.frame(SELECTION_REST.get()).is_some());
    assert!(page.frame(16.0).is_some(), "it never left");
}

/// `PROSE-FEAT-517`: the answer of an older selection shows nowhere.
#[test]
fn the_answer_of_an_older_selection_is_dropped() {
    let (mut page, block) = two_lines();
    page.select((block, 0), (block, 3));
    let _ = page.frame(0.0);
    let older = page.frame(SELECTION_REST.get()).expect("a question");
    page.ui.selection_asked();
    page.select((block, 0), (block, 13));
    page.answer(older);
    assert_eq!(
        page.words(),
        None,
        "one word was the count of the older one"
    );
    page.rest();
    assert_eq!(page.words(), Some(3));
}

/// `PROSE-FEAT-516`: an edit inside the selection counts it again, and the
/// last figure stands meanwhile.
#[test]
fn an_edit_of_a_peer_inside_the_selection_counts_it_again() {
    let (mut page, first) = two_lines();
    let blocks = page.logic.root_blocks();
    let last = *blocks.last().expect("a second line");
    page.select((blocks[0], 0), (last, 8));
    page.rest();
    assert_eq!(page.words(), Some(6));
    page.logic.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        text: "zero ".to_owned(),
    });
    page.lay();
    assert_eq!(page.words(), Some(6));
    page.rest();
    assert_eq!(page.words(), Some(7));
}

/// `CHROME-241`: the subtitle of the panel counts the words of the selected
/// text, across blocks, and none with no selection.
#[test]
fn the_selected_words_are_counted_across_blocks() {
    let (mut page, first) = two_lines();
    let last = *page.logic.root_blocks().last().expect("a second line");
    page.ui.set_caret((first, Pos::<DocChar>::ZERO));
    assert_eq!(page.frame(1000.0), None, "a caret asks nothing");
    assert_eq!(page.words(), None);
    page.select((last, 3), (first, 8));
    page.rest();
    assert_eq!(page.words(), Some(3), "\"three four\" and \"and\"");
}
