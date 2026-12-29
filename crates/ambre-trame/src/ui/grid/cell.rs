//! The cell data the view caches from the Logic thread, and the in-cell
//! editor.

use crate::logic::formula::text::CellText;
use crate::logic::formula::text::DisplayForm;
use crate::render::BODY_SIZE;
use crate::{CellPos, EditSession, MergeSpan};
use ambre_canvas::{TextEditor, TextEditorStyle};
use ambre_core::Rgb;
use ambre_core::id::{Id, Sheet};
use ambre_draw::Color;

/// A cached cell ready to render: text plus its pinned formatting runs.
#[derive(Clone)]
pub struct CellData {
    pub text: String,
    /// Raw cell text (formula source for formula cells, equal to `text`
    /// otherwise). Seeds the in-cell editor so formulas are editable as text.
    pub raw: CellText<DisplayForm>,
    pub bold: ambre_core::Weight,
    pub italic: ambre_core::Slant,
    /// Rich manual formatting (`trame-cell-styles`): underline run, alignments,
    /// wrap, text/fill colours, font family/size, border preset. Pinned to the
    /// cell, fed by [`DisplayCell`](crate::DisplayCell).
    pub underline: ambre_core::Underline,
    pub strikethrough: ambre_core::Strikethrough,
    pub h_align: crate::message::CellHAlign,
    /// What the computed value is (`DisplayCell::numeric`).
    pub numeric: crate::message::CellValueKind,
    /// What the cell shows when its room cannot hold its text
    /// (`DisplayCell::overwide`).
    pub overwide: crate::message::Overwide,
    pub v_align: crate::message::CellVAlign,
    pub wrap: ambre_core::Wrapping,
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
    pub ground: crate::message::CellGround,
    pub bar: Option<crate::message::CellBar>,
    pub font: Option<ambre_core::FontFamily>,
    pub size: Option<ambre_core::FontSize>,
    pub borders: crate::message::Borders,
    /// The block's extent on a merge master, `None` otherwise. Covered cells
    /// arrive with empty text and are simply rendered blank.
    pub merge_span: Option<MergeSpan>,
    /// The cell's row is hidden by the active shared filter (`trame-shared-filter`):
    /// the row axis collapses over it. Drives
    /// [`TrameUiState::hidden_rows`](super::TrameUiState::hidden_rows).
    pub is_filtered: crate::message::RowFilter,
    /// The link the cell stores (`DisplayCell::link`), unchecked.
    pub link: Option<ambre_core::LinkUrl>,
}

/// A blank cell, aligned as a sheet cell with no stored style
/// (`TRAME-326`).
impl Default for CellData {
    fn default() -> Self {
        Self {
            text: Default::default(),
            raw: Default::default(),
            bold: Default::default(),
            italic: Default::default(),
            underline: Default::default(),
            strikethrough: Default::default(),
            h_align: crate::message::CellHAlign::Auto,
            numeric: Default::default(),
            overwide: Default::default(),
            v_align: crate::message::CellVAlign::Bottom,
            wrap: Default::default(),
            fg: Default::default(),
            bg: Default::default(),
            ground: Default::default(),
            bar: Default::default(),
            font: Default::default(),
            size: Default::default(),
            borders: Default::default(),
            merge_span: Default::default(),
            is_filtered: Default::default(),
            link: Default::default(),
        }
    }
}

impl From<crate::DisplayCell> for CellData {
    /// The cell as the screen caches it, and as a printed page reads it: one
    /// conversion, so a page holds what the screen holds (`PDF-001`).
    fn from(cell: crate::DisplayCell) -> Self {
        Self {
            text: cell.text,
            raw: CellText::<DisplayForm>::new(cell.raw),
            bold: cell.bold,
            italic: cell.italic,
            underline: cell.underline,
            strikethrough: cell.strikethrough,
            h_align: cell.h_align,
            numeric: cell.numeric,
            overwide: cell.overwide,
            v_align: cell.v_align,
            wrap: cell.wrap,
            fg: cell.fg,
            bg: cell.bg,
            ground: cell.ground,
            bar: cell.bar,
            font: cell.font,
            size: cell.size,
            borders: cell.borders,
            merge_span: cell.merge_span,
            is_filtered: cell.is_filtered,
            link: cell.link,
        }
    }
}

impl CellData {
    /// Build the renderer's [`CellContent`](crate::render::CellContent) view of
    /// this cached cell, with `text` supplied by the caller. A merge master draws
    /// empty body text in the single-cell pass, its real text in the merge pass.
    pub fn content<'a>(&'a self, text: &'a str) -> crate::render::CellContent<'a> {
        crate::render::CellContent {
            text,
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            strikethrough: self.strikethrough,
            h_align: self.h_align,
            numeric: self.numeric,
            overwide: self.overwide,
            v_align: self.v_align,
            fg: self.fg,
            bg: self.bg,
            ground: self.ground,
            bar: self.bar,
            font: self.font.as_ref(),
            size: self.size,
            wrap: self.wrap,
            borders: self.borders,
            link: self.link.as_ref(),
        }
    }
}

/// In-progress edit of a single cell. A thin Trame wrapper over the shared
/// `ambre_canvas::TextEditor` core (parley `PlainEditor` + font-free `EditIntent`
/// queue), the same core Toile's element editor drives. All editing actions are
/// recorded as font-free intents and applied at paint time (`draw_edit`), where a
/// `FontContext` is live. A commit therefore reads the buffer only after that
/// flush.
///
/// The wrapper only binds the core to a cell. Every editing operation and
/// buffer accessor reaches the core through `Deref`/`DerefMut`. The named intent
/// constructors -- `insert`, `backspace`, the caret moves -- live on the core
/// now. Pointer hits push point intents the core resolves against its own layout
/// (no renderer-side byte-offset resolution).
pub struct CellEditor {
    /// The cell the editor is open on.
    pub at: CellPos,
    /// The token the Logic thread knows this session by (`TRAME-UI-160`).
    pub session: ambre_bus::Token<EditSession>,
    /// The shared editor core (drawn by `renderer::draw_edit`).
    pub(crate) core: TextEditor,
    /// The sheet the session opened on. The grid may show another one while a
    /// formula is open (`TRAME-UI-361`).
    pub(crate) sheet: Id<Sheet>,
}

impl CellEditor {
    /// Open an editor on cell `at` seeded with `text`, caret at the end. The
    /// pinned style is a placeholder; `draw_edit` re-pins it from the cell's
    /// formatting each paint before flushing.
    pub fn new(
        at: CellPos,
        sheet: Id<Sheet>,
        session: ambre_bus::Token<EditSession>,
        text: String,
    ) -> Self {
        let style = TextEditorStyle {
            weight: ambre_core::Bounded::<ambre_core::FontWeight>::REGULAR,
            italic: ambre_core::Slant::Upright,
            family: ambre_core::FontFamily::Sans,
            base_size: BODY_SIZE,
            color: Color::from_rgba8(0, 0, 0, 255),
            underline: ambre_core::Underline::Plain,
            strikethrough: ambre_core::Strikethrough::Plain,
            line_height: ambre_canvas::LineHeight::Metrics,
        };
        Self {
            at,
            session,
            core: TextEditor::new(&text, style),
            sheet,
        }
    }

    /// The command that commits `text`. It names the session, never a
    /// position, so the Logic thread writes to the cell the session opened on
    /// (`TRAME-UI-160`).
    pub fn commit_command(&self, text: String) -> crate::TrameCommand {
        crate::TrameCommand::CommitCellEdit {
            session: self.session,
            text,
        }
    }

    /// The currently selected substring, or empty when nothing is selected.
    /// Font-free (safe inside a clipboard `copy` / `cut` event). Trame wants a
    /// plain `String`; the core returns an `Option`.
    pub fn selected_text(&self) -> String {
        self.core.selected_text().unwrap_or_default()
    }
}

// Every editing operation and buffer accessor lives on the shared core; the
// wrapper only binds it to a cell. Deref exposes `insert`, `backspace`,
// the caret/selection moves, `text`, `set_text` and `push` directly on a
// `CellEditor`. The inherent `selected_text` above shadows the core's, for the
// Trame `String` signature.
impl std::ops::Deref for CellEditor {
    type Target = TextEditor;
    fn deref(&self) -> &TextEditor {
        &self.core
    }
}

impl std::ops::DerefMut for CellEditor {
    fn deref_mut(&mut self) -> &mut TextEditor {
        &mut self.core
    }
}
