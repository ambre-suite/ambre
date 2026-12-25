//! The state of the walk: the reader, its stack of open elements, and the
//! tables it is reading.

use std::collections::BTreeMap;

use ambre_core::Count;
use ambre_core::index::{Axis, Len, Pos, Span};
use ambre_prose_form::clip::{ClipBlock, ClipKind, ClipRun, ClipValue};
use ambre_prose_form::{FormReport, MarkKey};

use crate::engine::prose::html_read::document::ListNesting;
use crate::engine::prose::html_read::mark_root::{MarkRoot, MarkValue};
use crate::engine::prose::html_read::picture::Pictures;
use crate::markup::HtmlNode;

pub(super) enum Step {
    Enter(Pos<HtmlNode>),
    Leave,
}

/// Whose style an element carries: the author's for this text, or a page's
/// theme on a block that holds blocks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StyleOrigin {
    Author,
    Theme,
}

/// What a flush does with a block that holds no text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum EmptyBlock {
    Drop,
    Keep,
}

/// Whether the walk is inside preformatted text, where code is the block's.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Flow {
    Normal,
    Pre,
}

/// A block element the walk is inside.
pub(super) struct Open {
    pub(super) kind: ClipKind,
    /// What its close does when it holds no text.
    pub(super) empty: EmptyBlock,
    /// Whether a block was written inside it, so its own close adds none.
    pub(super) touched: Touched,
}

/// Whether a block was written inside an open element.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Touched {
    Untouched,
    Written,
}

/// What an element opened that its close undoes, beside its marks.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Opened {
    /// Nothing but marks.
    #[default]
    Inline,
    /// A list.
    List,
    /// A block.
    Block,
    /// A preformatted block.
    Pre,
}

/// What leaving an element undoes.
#[derive(Default)]
pub(super) struct Frame {
    pub(super) restore: Vec<(MarkRoot, Option<MarkValue>)>,
    pub(super) opened: Opened,
    /// The part of a kept table the element opened.
    pub(super) table: TablePart,
}

/// The part of a table an element opens, as the walk keeps it.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum TablePart {
    /// No part of a kept table.
    #[default]
    Outside,
    /// A table, kept or flattened.
    Table,
    /// A cell of the kept table.
    Cell,
}

/// The part of a table an element names: `table`, `tr`, `td` or `th`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TableTag {
    Table,
    Row,
    Cell,
    Other,
}

/// The span attribute of a table cell.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SpanAttr {
    Colspan,
    Rowspan,
}

/// The places of the blocks the walk wrote, in order.
#[derive(PartialEq, Eq)]
pub(super) enum ReadBlock {}

impl Axis for ReadBlock {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ReadBlock");
}

/// A row of a pasted table's grid.
#[derive(PartialEq, Eq)]
pub(super) enum GridRow {}

impl Axis for GridRow {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("GridRow");
}

/// A column of a pasted table's grid.
#[derive(PartialEq, Eq)]
pub(super) enum GridCol {}

impl Axis for GridCol {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("GridCol");
}

/// The widest table a paste lays out on its grid: the column cap of a Word
/// table, 63, rounded up. A wider one reads as one block or more per cell,
/// so a crafted span never grows the grid past this many slots per row.
pub(super) const COLUMNS_MAX: Len<GridCol> = Len::new(64);

/// The largest spans an HTML cell may ask for, as a browser clamps them.
pub(super) const COLSPAN_MAX: Len<GridCol> = Len::new(1000);

pub(super) const ROWSPAN_MAX: Len<GridRow> = Len::new(65_534);

/// How many rows a cell covers, as its `rowspan` asks.
#[derive(Clone, Copy)]
pub(super) enum RowReach {
    /// This many rows, its own included.
    Rows(Len<GridRow>),
    /// Every row to the end of the table: a `rowspan` of zero.
    ToEnd,
}

/// One cell of a kept table, as the walk read it: the blocks it wrote, and
/// the span its attributes ask for.
pub(super) struct ReadCell {
    pub(super) blocks: Span<ReadBlock>,
    pub(super) cols: Len<GridCol>,
    pub(super) rows: RowReach,
}

/// A table the walk is inside. Only the outermost one is kept: a table in a
/// cell reads as its blocks.
pub(super) enum OpenTable {
    Kept(ReadTable),
    Flattened,
}

/// A kept table: the blocks the walk wrote inside it, and its cells row by
/// row. A block inside the table and in no cell, a caption for example,
/// lands before the table.
pub(super) struct ReadTable {
    pub(super) blocks: Span<ReadBlock>,
    pub(super) rows: Vec<Vec<ReadCell>>,
}

#[derive(Default)]
pub(super) struct Reader {
    pub(super) blocks: Vec<ClipBlock>,
    pub(super) runs: Vec<ClipRun>,
    pub(super) open: Vec<Open>,
    pub(super) lists: Vec<ClipKind>,
    pub(super) marks: BTreeMap<MarkKey, MarkValue>,
    /// `marks` in the shape a run carries, rebuilt when they change.
    pub(super) current: Vec<(MarkKey, ClipValue)>,
    pub(super) frames: Vec<Frame>,
    pub(super) pre: usize,
    /// The list nesting of each block of `blocks`.
    pub(super) nesting: Vec<Count<ListNesting>>,
    pub(super) losses: FormReport,
    /// The tables the walk is inside, the outermost first.
    pub(super) open_tables: Vec<OpenTable>,
    /// The kept tables the walk closed, in document order.
    pub(super) tables: Vec<ReadTable>,
    /// The pictures of a paste, `None` for an import, which takes none.
    pub(super) pictures: Option<Pictures>,
}
