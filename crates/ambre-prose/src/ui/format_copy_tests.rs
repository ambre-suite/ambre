//! The copy of a format in the view: the mode, the two commands and the
//! selection the pointer makes.

use super::*;
use crate::message::FormatStep;
use crate::ui::commands::{COPY_FORMAT, PASTE_FORMAT};
use crate::ui::format_copy::FormatCopy;

/// Two paragraphs, the first bold and selected.
fn bold_source() -> (Rig, BlockId, BlockId) {
    let mut rig = Rig::new(&["hello world", "second words"]);
    let (first, second) = (rig.blocks()[0], rig.blocks()[1]);
    marked(&mut rig, first, (0, 5), "b");
    rig.select(first, 0, 5);
    (rig, first, second)
}

fn now(ms: f64) -> Instant<PageLoad> {
    Instant::<PageLoad>::new(ms)
}

impl Rig {
    /// Hand a command id in as a control does, and let it act.
    fn control(&mut self, id: StaticKey<Commands>) {
        self.input(ProseInput::Format(id));
        self.deliver();
        self.lay();
    }

    /// Select a range with a drag of the pointer.
    fn drag(&mut self, block: BlockId, from: u32, to: u32, at: f64) {
        let (start, end) = (self.point_of(block, from), self.point_of(block, to));
        self.press(start, false, now(at));
        self.input(ProseInput::Drag {
            at: view_at(end.0, end.1),
        });
        self.input(ProseInput::Release);
        self.deliver();
        self.lay();
    }

    fn steps(&self, step: FormatStep) -> usize {
        self.sent
            .iter()
            .filter(|c| matches!(c, ProseCommand::CopyFormat { step: s, .. } if *s == step))
            .count()
    }

    /// The bold text of a block.
    fn bold(&self, block: BlockId) -> String {
        self.logic
            .resolved_runs(&block)
            .into_iter()
            .filter(|(_, style)| style.bold.as_bool())
            .map(|(text, _)| text)
            .collect()
    }
}

/// `PROSE-UI-533`: after one press, the next selection of the pointer takes
/// the format, once. A press that selects nothing keeps the mode.
#[test]
fn one_press_formats_the_next_selection_of_the_pointer_once() {
    let (mut rig, _, second) = bold_source();
    rig.control(COPY_FORMAT);
    assert!(rig.ui.toolbar().copying != FormatCopy::Off);
    let caret = rig.point_of(second, 2);
    rig.press(caret, false, now(0.0));
    rig.input(ProseInput::Release);
    assert!(
        rig.ui.toolbar().copying != FormatCopy::Off,
        "a caret takes nothing"
    );
    assert_eq!(rig.steps(FormatStep::Lay), 0);
    rig.drag(second, 0, 6, 5_000.0);
    assert_eq!(rig.bold(second), "second");
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Off);
    rig.drag(second, 7, 12, 10_000.0);
    assert_eq!(rig.bold(second), "second", "the mode served once");
    rig.logic.handle_command(ProseCommand::Undo);
    assert_eq!(rig.bold(second), "", "one undo takes the lay back");
}

/// `PROSE-UI-533`: a double press on a word selects it, so the word takes
/// the format.
#[test]
fn a_double_press_on_a_word_takes_the_format() {
    let (mut rig, _, second) = bold_source();
    rig.control(COPY_FORMAT);
    let word = rig.point_of(second, 8);
    for at in [0.0, 100.0] {
        rig.press(word, false, now(at));
        rig.input(ProseInput::Release);
    }
    rig.deliver();
    assert_eq!(rig.bold(second), "words");
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Off);
}

/// `PROSE-UI-534`: a second press on the same selection keeps the mode over
/// several selections, and a third ends it. A press on another selection
/// takes its format instead.
#[test]
fn a_double_press_keeps_the_mode_and_a_third_ends_it() {
    let (mut rig, first, second) = bold_source();
    rig.control(COPY_FORMAT);
    rig.control(COPY_FORMAT);
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Kept);
    assert_eq!(rig.steps(FormatStep::Take), 1);
    rig.drag(second, 0, 6, 0.0);
    rig.drag(second, 7, 12, 5_000.0);
    assert_eq!(rig.bold(second), "secondwords");
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Kept);
    rig.control(COPY_FORMAT);
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Off);

    rig.select(first, 0, 5);
    rig.control(COPY_FORMAT);
    rig.select(first, 6, 11);
    rig.control(COPY_FORMAT);
    assert!(matches!(rig.ui.toolbar().copying, FormatCopy::Once(_)));
    rig.drag(second, 0, 6, 10_000.0);
    assert_eq!(rig.bold(second), "words", "the plain text was taken last");
}

/// `PROSE-UI-535`: the pointer shows the copy while the mode is on, over a
/// link too, and the link again once it is off.
#[test]
fn the_pointer_shows_the_copy_over_a_link_too() {
    use crate::ui::annotate::PageCursor;
    let (mut rig, block) = linked();
    let (link, text) = (rig.point_of(block, 7), rig.point_of(block, 2));
    let shown = |rig: &Rig| [link, text].map(|(x, y)| rig.ui.page_cursor(Some(view_at(x, y))));
    let off = [PageCursor::Link, PageCursor::Text];
    assert_eq!(shown(&rig), off);
    rig.select(block, 0, 4);
    rig.control(COPY_FORMAT);
    assert_eq!(shown(&rig), [PageCursor::CopyFormat; 2]);
    rig.key(ProseKey::Escape, false, false);
    assert_eq!(shown(&rig), off);
}

/// `PROSE-UI-536`: Escape ends the mode, and leaves the selection and its
/// bar. The next one hides the bar. It ends the mode with nothing in focus
/// too.
#[test]
fn escape_ends_the_mode_and_nothing_else() {
    let (mut rig, _, second) = bold_source();
    rig.control(COPY_FORMAT);
    rig.control(COPY_FORMAT);
    rig.drag(second, 0, 6, 0.0);
    assert!(rig.key(ProseKey::Escape, false, false));
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Off);
    assert!(rig.ui.toolbar().visible(), "the bar stays");
    rig.key(ProseKey::Escape, false, false);
    assert!(!rig.ui.toolbar().visible());

    rig.control(COPY_FORMAT);
    rig.ui.cursor = None;
    assert!(rig.key(ProseKey::Escape, false, false));
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Off);
}

/// `PROSE-UI-537`: the paste writes over the selection of the keys, or over
/// the word of a caret, as often as asked. A selection of the keys alone
/// takes nothing.
#[test]
fn the_paste_lays_over_a_selection_or_the_word_of_the_caret() {
    let (mut rig, _, second) = bold_source();
    rig.control(COPY_FORMAT);
    rig.ui.set_caret((second, Pos::<DocChar>::ZERO));
    for _ in 0..3 {
        rig.key(ProseKey::Right, true, false);
    }
    assert_eq!(rig.steps(FormatStep::Lay), 0, "the keys lay nothing");
    rig.control(PASTE_FORMAT);
    assert_eq!(rig.bold(second), "sec");
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Off);
    rig.ui.set_caret((second, Pos::<DocChar>::new(9)));
    rig.control(PASTE_FORMAT);
    assert_eq!(rig.bold(second), "secwords");
}

/// `PROSE-UI-538`: with nothing in focus, a take starts no mode.
#[test]
fn nothing_in_focus_starts_no_mode() {
    let (mut rig, _, _) = bold_source();
    rig.ui.cursor = None;
    rig.control(COPY_FORMAT);
    rig.control(PASTE_FORMAT);
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Off);
    assert_eq!(rig.steps(FormatStep::Take), 0);
    assert_eq!(rig.steps(FormatStep::Lay), 0);
}

/// `PROSE-UI-538`: a selection of cells gives no format and takes none, and
/// the mode waits for a selection of text.
#[test]
fn a_selection_of_cells_takes_no_format() {
    use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
    let (mut rig, first, _) = bold_source();
    rig.logic.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(first),
        rows: ambre_core::index::Len::new(2),
        cols: ambre_core::index::Len::new(2),
    });
    let table = the_table(&rig.logic);
    let cells = [(0, 0), (1, 1)].map(|(row, col)| {
        crate::logic::outcome::block_id(first_block_of(
            &rig.logic,
            cell_at(&rig.logic, table, row, col),
        ))
    });
    rig.lay();
    let over_cells = Some(CursorPosition {
        block_id: cells[1],
        offset: Pos::<DocChar>::ZERO,
        anchor: Some((cells[0], Pos::<DocChar>::ZERO)),
    });
    rig.ui.cursor = over_cells;
    assert!(rig.ui.cell_range().is_some());
    rig.control(COPY_FORMAT);
    assert_eq!(rig.ui.toolbar().copying, FormatCopy::Off);
    rig.select(first, 0, 5);
    rig.control(COPY_FORMAT);
    rig.ui.cursor = over_cells;
    rig.control(PASTE_FORMAT);
    assert_eq!(rig.steps(FormatStep::Lay), 0);
    assert!(rig.ui.toolbar().copying != FormatCopy::Off);
}

/// `PROSE-UI-537`: a format laid over a Select all reaches the text alone, and
/// the pictures at its edges stay as they were.
#[test]
fn a_format_laid_over_a_select_all_leaves_the_pictures_alone() {
    let mut rig = between_pictures("hello");
    let blocks = rig.logic.root_blocks();
    let before = rig.ui.shaped.pictures.clone();
    assert_eq!(before.len(), 2, "a picture on each side");
    marked(&mut rig, blocks[1], (0, 2), "b");
    rig.select(blocks[1], 0, 2);
    rig.control(COPY_FORMAT);
    rig.key(ProseKey::SelectAll, false, true);
    rig.control(PASTE_FORMAT);
    assert_eq!(rig.bold(blocks[1]), "hello");
    assert_eq!(rig.logic.root_blocks(), blocks);
    assert_eq!(rig.ui.shaped.pictures, before);
}
