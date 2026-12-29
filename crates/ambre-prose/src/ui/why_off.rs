//! Why a command of the page cannot run where the caret is
//! (`ambre-spec-shell.md` section 2, a command that is off).
//!
//! One function answers for every surface: the bars, the panel, the menus,
//! the palette and the chords. The view asks it with the state it holds, and
//! the chrome with the [`Place`] the view last published.

use ambre_commands::{TitleWords, words};
use ambre_core::{Commands, Flag as _, StaticKey};

use super::commands as c;
use super::panel::{CaretSuggestion, TableFocus, TextSelected};
use super::state::ProseUiState;
use super::table_picker::{NO_BLOCK_IN_A_BAND, NO_TABLE_IN_A_CELL};
use super::toolbar::BarPrompt;
use crate::message::EditMode;

const NO_TEXT: TitleWords = words!("Select some text first");
const NO_CARET_IN_TEXT: TitleWords = words!("Put the caret in a text first");
const NO_TABLE: TitleWords = words!("Put the caret in a table first");
const NO_MERGE: TitleWords = words!("Put the caret in a merged cell first");
const NO_NOTE: TitleWords = words!("Put the caret in a footnote first");
const NO_SUGGESTION: TitleWords = words!("Put the caret in a suggestion first");
const NO_FORMAT_OF_CELLS: TitleWords = words!("A format is copied from text, not from cells");
const NO_FORMAT_OF_A_PICTURE: TitleWords =
    words!("A format is copied from text, not from a picture");
const NO_JUSTIFIED_PICTURE: TitleWords = words!("A picture stands left, centred or right");
const NO_JUSTIFIED_BAND: TitleWords = words!("A header and a footer stand left, centred or right");
const NO_MARK_IN_CONTENTS: TitleWords =
    words!("The text of a table of contents comes from its headings");
const NO_FORMAT_COPIED: TitleWords = words!("Copy a format first");
const NO_TWO_CELLS: TitleWords = words!("Select two cells or more first");
const NO_TWO_COLUMNS: TitleWords = words!("Select cells of two columns or more first");
const NO_TWO_ROWS: TitleWords = words!("Select cells of two rows or more first");
const NO_SEPARATOR_IN_A_CELL: TitleWords = words!("A cell holds no separator");
const NO_HEADING_OF_CODE: TitleWords = words!("A block of code cannot be a heading");
const NO_CONTENTS: TitleWords = words!("Put the caret in a table of contents first");
const NO_PICTURE: TitleWords = words!("Select a picture first");
const NO_FOOTNOTE_SUGGESTED: TitleWords = words!("Footnote: off while you suggest changes");
const NO_REFERENCE_SUGGESTED: TitleWords = words!("Cross reference: off while you suggest changes");
const NO_MOVE_SUGGESTED: TitleWords = words!("Move: off while you suggest changes");
const NO_BLOCK_ABOVE: TitleWords = words!("Move up: nothing stands above");
const NO_BLOCK_BELOW: TitleWords = words!("Move down: nothing stands below");
const NO_BLOCK_DELETION_SUGGESTED: TitleWords =
    words!("Delete block: off while you suggest changes");
const NO_DELETION_SUGGESTED: TitleWords = words!("Delete footnote: off while you suggest changes");

ambre_core::define_flag! {
    /// Whether the cells a control writes over are one merged cell.
    pub enum Merged {
        /// No cell, a cell on its own, or several.
        Apart,
        /// One merged cell.
        Whole,
    }
}

ambre_core::define_flag! {
    /// Whether a block stands on one side of the blocks a key moves.
    pub enum Beyond {
        /// One does, or the view waits for the layout of a move.
        Block,
        /// None does: a move that way changes nothing (`PROSE-UI-717`).
        Nothing,
    }
}

ambre_core::define_flag! {
    /// Whether the user copied a format of the document.
    pub enum FormatTaken {
        /// They copied none.
        No,
        /// They copied one, and the Logic thread holds it.
        Yes,
    }
}

/// The one-line text that holds the caret, beside the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aside {
    /// The caret is in the page, or nowhere.
    #[default]
    None,
    /// A header or a footer.
    Band,
    /// A footnote.
    Note,
}

/// The block with commands of its own that holds the focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Block {
    /// Any other block.
    #[default]
    Plain,
    /// A selected picture.
    Picture,
    /// A caret in a table of contents.
    Contents,
    /// A caret in a block of code.
    Code,
}

/// What the commands of the page depend on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// Whether a range is selected, of text or of cells.
    pub selected: TextSelected,
    pub table: TableFocus,
    pub merged: Merged,
    pub aside: Aside,
    pub block: Block,
    pub format: FormatTaken,
    pub suggestion: CaretSuggestion,
    pub mode: EditMode,
    /// Above, then below, the blocks a key moves.
    pub beyond: (Beyond, Beyond),
}

impl Place {
    /// Why `id` cannot run here, and `None` for a command that runs.
    #[must_use]
    pub fn why_off(self, id: StaticKey<Commands>) -> Option<TitleWords> {
        let in_cells = matches!(
            self.table,
            TableFocus::Cells { .. } | TableFocus::Table { .. }
        );
        let in_table = self.table != TableFocus::Outside;
        let no_range = self.selected == TextSelected::Empty;
        let suggesting = self.mode == EditMode::Suggesting;
        let on_picture = self.block == Block::Picture;
        let in_contents = self.block == Block::Contents;
        match id {
            _ if c::PICTURE_MENU.contains(&id) => (!on_picture).then_some(NO_PICTURE),
            _ if c::CONTENTS_MENU.contains(&id) => (!in_contents).then_some(NO_CONTENTS),
            c::JUSTIFY if on_picture => Some(NO_JUSTIFIED_PICTURE),
            c::JUSTIFY if self.aside == Aside::Band => Some(NO_JUSTIFIED_BAND),
            c::COPY_FORMAT | c::PASTE_FORMAT if on_picture => Some(NO_FORMAT_OF_A_PICTURE),
            _ if c::mark_key(id).is_some() || c::case_step(id).is_some() => match self.block {
                Block::Picture => Some(NO_TEXT),
                Block::Contents => Some(NO_MARK_IN_CONTENTS),
                Block::Plain | Block::Code => None,
            },
            _ if c::heading_level(id).is_some() => match self.block {
                Block::Contents => Some(NO_MARK_IN_CONTENTS),
                Block::Code => Some(NO_HEADING_OF_CODE),
                Block::Plain | Block::Picture => None,
            },
            c::FOOTNOTE if in_contents => Some(NO_MARK_IN_CONTENTS),
            _ if BarPrompt::of(id).is_some() => (no_range || in_cells).then_some(NO_TEXT),
            c::CLEAR_FORMATTING | c::ZOOM_TO_SELECTION => no_range.then_some(NO_TEXT),
            c::COPY_FORMAT | c::PASTE_FORMAT if in_cells => Some(NO_FORMAT_OF_CELLS),
            c::PASTE_FORMAT => (self.format == FormatTaken::No).then_some(NO_FORMAT_COPIED),
            c::ACCEPT_SUGGESTION | c::REJECT_SUGGESTION => {
                (self.suggestion == CaretSuggestion::Outside).then_some(NO_SUGGESTION)
            }
            c::DELETE_FOOTNOTE if self.aside == Aside::Note && suggesting => {
                Some(NO_DELETION_SUGGESTED)
            }
            _ if c::NOTE_MENU.contains(&id) => (self.aside != Aside::Note).then_some(NO_NOTE),
            c::INSERT_TEXT
            | c::INSERT_PICTURE
            | c::INSERT_TABLE
            | c::INSERT_SEPARATOR
            | c::INSERT_PAGE_BREAK
            | c::INSERT_SECTION_BREAK
            | c::FOOTNOTE
                if self.aside != Aside::None =>
            {
                Some(NO_BLOCK_IN_A_BAND)
            }
            c::INSERT_SEPARATOR => in_table.then_some(NO_SEPARATOR_IN_A_CELL),
            c::INSERT_TABLE => in_table.then_some(NO_TABLE_IN_A_CELL),
            c::FOOTNOTE => suggesting.then_some(NO_FOOTNOTE_SUGGESTED),
            c::MOVE_UP | c::MOVE_DOWN | c::DELETE_BLOCK if self.aside != Aside::None => {
                Some(NO_BLOCK_IN_A_BAND)
            }
            c::MOVE_UP | c::MOVE_DOWN if suggesting => Some(NO_MOVE_SUGGESTED),
            c::MOVE_UP => (self.beyond.0 == Beyond::Nothing).then_some(NO_BLOCK_ABOVE),
            c::MOVE_DOWN => (self.beyond.1 == Beyond::Nothing).then_some(NO_BLOCK_BELOW),
            c::DELETE_BLOCK => suggesting.then_some(NO_BLOCK_DELETION_SUGGESTED),
            // A picture and a table of contents hold no text of their own to
            // refer from (`PROSE-UI-739`).
            c::INSERT_REFERENCE if on_picture || in_contents => Some(NO_CARET_IN_TEXT),
            c::INSERT_REFERENCE => suggesting.then_some(NO_REFERENCE_SUGGESTED),
            c::INSERT_SIGN if on_picture => Some(NO_CARET_IN_TEXT),
            c::INSERT_SIGN => (self.block == Block::Contents).then_some(NO_MARK_IN_CONTENTS),
            _ if super::table_write::table_command(id).is_some() && !in_table => Some(NO_TABLE),
            c::TABLE_UNMERGE => (self.merged == Merged::Apart).then_some(NO_MERGE),
            c::TABLE_MERGE | c::TABLE_MERGE_ACROSS | c::TABLE_MERGE_DOWN => self.no_merge(id),
            _ => None,
        }
    }

    /// Why the merge `id` joins no two cells of the selection.
    fn no_merge(self, id: StaticKey<Commands>) -> Option<TitleWords> {
        let (rows, cols) = match self.table {
            TableFocus::Cells { rows, cols, .. } | TableFocus::Table { rows, cols } => {
                (rows.get(), cols.get())
            }
            TableFocus::Outside | TableFocus::Caret | TableFocus::Text => (1, 1),
        };
        if rows.max(cols) < 2 {
            return Some(NO_TWO_CELLS);
        }
        match id {
            c::TABLE_MERGE_ACROSS => (cols < 2).then_some(NO_TWO_COLUMNS),
            c::TABLE_MERGE_DOWN => (rows < 2).then_some(NO_TWO_ROWS),
            _ => None,
        }
    }
}

impl ProseUiState {
    /// Where the caret and the selection are now.
    #[must_use]
    pub fn place(&self) -> Place {
        let aside = if self.note_focus().is_some() {
            Aside::Note
        } else if self.band_focus().is_some() {
            Aside::Band
        } else {
            Aside::None
        };
        let block = if self.selected_picture().is_some() {
            Block::Picture
        } else if self.contents_focus().is_some() {
            Block::Contents
        } else if self.code_focus().is_some() {
            Block::Code
        } else {
            Block::Plain
        };
        Place {
            selected: TextSelected::from_bool(self.selection().is_some()),
            table: self.table_focus(),
            merged: Merged::from_bool(self.cell_scope().is_some_and(|s| s.region.is_some())),
            aside,
            block,
            format: self.format_taken,
            suggestion: CaretSuggestion::from_bool(self.suggestion_at_caret().is_some()),
            mode: self.edit_mode,
            beyond: self.beyond_blocks(),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "why_off_tests.rs"]
mod tests;
