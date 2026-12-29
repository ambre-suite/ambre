//! The shaped layout: every block of a layout as the view draws it, and the
//! window of pages it holds. It also holds the shape of each table and
//! picture (`features/ambre-spec-prose-page-rendering.md section 2`).

use super::run::{CellBlock, CellStyle, Flow, RunChar, ShapeCell, ShapedRun};
use crate::logic::layout::pass::PageLayout;
use crate::logic::layout::place::BlockLayout;
use crate::message::Page;
use ambre_bus::app::grid::{Col, Row};
use ambre_core::id::{Footnote, Id};
use ambre_core::index::{Axis, IdxVec, Len, MeasuresAs, Pos, Span};
use ambre_core::{Doc, Px};
use loro::TreeID;
use std::collections::HashMap;
use std::sync::Arc;

/// The stamp the paginator puts on each layout it shapes. It only grows, so
/// the view keeps the newest layout it was handed and drops an older one
/// (`PROSE-UI-016`).
pub enum LayoutVersion {}

impl ambre_core::SeqKind for LayoutVersion {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("LayoutVersion");
}

/// One layout as the view receives it: the pages, the runs to draw on
/// them, and the indices the view reads them through.
///
/// It is a whole value, stamped with the version the paginator gave it. The
/// view keeps the newest it has seen and drops an older one
/// (`PROSE-UI-016`). The indices are built here, on the thread that lays
/// out, so taking a layout costs the view a pointer (`PROSE-UI-205`).
///
/// It carries the pages the view asked for, not the document
/// (`PROSE-125`). The page geometry and the page count are the document's,
/// so the column and the scroll range stay whole. The blocks, the runs and
/// the tables are those of the pages in [`ShapedLayout::pages`] alone.
#[derive(Clone, Debug, Default)]
pub struct ShapedLayout {
    pub version: ambre_core::Seq<LayoutVersion>,
    /// The page geometry of the document, with the blocks of the window.
    pub layout: Arc<PageLayout>,
    /// The run of every block the window draws text for: body, bands and
    /// notes alike.
    pub blocks: HashMap<TreeID, ShapedRun>,
    /// The number of every footnote the window draws, beside its text.
    pub notes: HashMap<Id<Footnote>, ShapedRun>,
    /// The text of each band that holds a field, as each page of the window
    /// draws it in the band's alignment (`PROSE-UI-047`). Its fields resolve
    /// from that page.
    pub band_pages: HashMap<(TreeID, Pos<Page>), BandRun>,
    /// The cells of every table of the window, placed and shaped.
    pub tables: HashMap<TreeID, Arc<TableShape>>,
    /// The box, the alternative text and the caption of every picture of
    /// the window.
    pub pictures: HashMap<TreeID, Arc<PictureShape>>,
    /// The name of every code block of the window (`PROSE-UI-678`).
    pub codes: HashMap<TreeID, crate::message::CodeName>,
    /// The marker every list item of the window draws: a bullet or its
    /// number, which the view shapes in the item's style.
    /// The text of each list item's marker, with the style of the item and
    /// where the marker starts from the left edge of its text.
    pub markers: HashMap<TreeID, (String, super::markers::ListMark)>,
    /// Where each text block a cell of `tables` holds sits: its table, its
    /// cell and its place in the cell.
    cells: HashMap<TreeID, CellAt>,
    /// Every block of the document, by its place in the flow. The Logic
    /// thread shares one map between the layouts it hands, and builds it
    /// again only when a block is added, removed or moved.
    order: Arc<HashMap<TreeID, Pos<Flow>>>,
    /// The place in the flow of the first block of `layout`.
    first_index: Pos<Flow>,
    /// The pages the window carries.
    pages: Span<Page>,
    /// The first and the last block of the document that hold text.
    ends: Option<TextEnds>,
    /// The blocks each page of the window shows, by their place in the flow.
    /// A frame reads its pages and never the whole document (`PROSE-UI-007`).
    page_blocks: IdxVec<WindowPage, Vec<Pos<Flow>>>,
    /// The system the lengths of the document read in, by its locale: the
    /// unit of the ruler (`PROSE-UI-375`).
    pub measure: ambre_client_core::MeasureSystem,
    /// The forms typed punctuation takes, by the language of the document
    /// (`PROSE-FEAT-478`).
    pub typography: Option<crate::logic::typography::Typography>,
}

/// The run of a band that holds a field, as one page draws it.
#[derive(Clone, Debug)]
pub struct BandRun {
    pub run: ShapedRun,
    /// Where each field sits, which the caret and a press read.
    pub fields: Arc<[crate::logic::document::band::BandField]>,
}

/// A page of the window a layout carries, its first page being zero.
#[derive(PartialEq, Eq)]
pub enum WindowPage {}

impl Axis for WindowPage {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WindowPage");
}

/// The window counts the document's pages: a count of pages is the same.
impl MeasuresAs<WindowPage> for Page {}

/// Where a text block sits in the tables of a layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CellAt {
    table: TreeID,
    cell: Pos<ShapeCell>,
    block: Pos<CellBlock>,
}

/// The two ends of the text of a document, which a selection of the whole
/// document runs between (`PROSE-UI-167`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextEnds {
    pub first: TreeID,
    pub last: TreeID,
    /// The length of the last block, in code points.
    pub last_len: Len<RunChar>,
    /// The first and the last block of the flow, which may hold no text: a
    /// picture before the first text, or after the last (`PROSE-UI-544`).
    pub edges: (TreeID, TreeID),
}

/// Where a window sits in the document it was cut from.
#[derive(Clone, Debug, Default)]
pub struct Window {
    /// The place in the flow of the first block the window carries.
    pub first_index: Pos<Flow>,
    /// The pages the window carries.
    pub pages: Span<Page>,
    /// Every block of the document, by its place in the flow.
    pub order: Arc<HashMap<TreeID, Pos<Flow>>>,
    pub ends: Option<TextEnds>,
}

impl ShapedLayout {
    /// A layout of the whole document and its runs, with the indices built
    /// from them.
    #[must_use]
    pub fn new(
        version: ambre_core::Seq<LayoutVersion>,
        layout: Arc<PageLayout>,
        blocks: HashMap<TreeID, ShapedRun>,
        notes: HashMap<Id<Footnote>, ShapedRun>,
        tables: HashMap<TreeID, Arc<TableShape>>,
    ) -> Self {
        let ends = text_ends(layout.blocks.iter().map(|block| {
            let run = blocks.get(&block.block_id);
            (block.block_id, run.map(|run| run.data().len()))
        }));
        let window = Window {
            first_index: Pos::<Flow>::ZERO,
            pages: layout.page_count.span(),
            order: Arc::new(order_of(&layout.blocks)),
            ends,
        };
        let cells = tables
            .iter()
            .flat_map(|(table, shape)| {
                shape.cells.iter_enumerated().flat_map(move |(cell, held)| {
                    held.blocks
                        .iter_enumerated()
                        .map(move |(block, (id, _, _))| {
                            (
                                *id,
                                CellAt {
                                    table: *table,
                                    cell,
                                    block,
                                },
                            )
                        })
                })
            })
            .collect();
        Self {
            version,
            layout,
            blocks,
            notes,
            tables,
            cells,
            ..Self::default()
        }
        .with_window(window)
    }

    /// The same layout, with the pictures of its window.
    #[must_use]
    pub fn with_pictures(mut self, pictures: HashMap<TreeID, Arc<PictureShape>>) -> Self {
        self.pictures = pictures;
        self
    }

    /// The same layout, with the names of the code blocks of its window.
    #[must_use]
    pub fn with_codes(mut self, codes: HashMap<TreeID, crate::message::CodeName>) -> Self {
        self.codes = codes;
        self
    }

    /// The same layout, with the markers of the list items of its window.
    #[must_use]
    pub fn with_markers(
        mut self,
        markers: HashMap<TreeID, (String, super::markers::ListMark)>,
    ) -> Self {
        self.markers = markers;
        self
    }

    /// The cell that holds text block `block`, and its run there.
    #[must_use]
    pub fn cell_run(&self, block: &TreeID) -> Option<(&CellShape, &ShapedRun)> {
        let at = self.cells.get(block)?;
        let cell = self.tables.get(&at.table)?.cells.get(at.cell)?;
        let (_, _, run) = cell.blocks.get(at.block)?;
        Some((cell, run))
    }

    /// The table that holds text block `block`, the cell of its shape that
    /// holds it, and its place in that cell.
    #[must_use]
    pub fn cell_at(&self, block: &TreeID) -> Option<(TreeID, Pos<ShapeCell>, Pos<CellBlock>)> {
        self.cells
            .get(block)
            .map(|at| (at.table, at.cell, at.block))
    }

    /// The same layout, read as the window `window` describes.
    #[must_use]
    pub fn with_window(mut self, window: Window) -> Self {
        let first = window.pages.start;
        let mut page_blocks: IdxVec<WindowPage, Vec<Pos<Flow>>> =
            vec![Vec::new(); window.pages.len().to_usize()].into();
        for (local, block) in self.layout.blocks.iter().enumerate() {
            for page in block.page_span() {
                let at = page_offset(first, page);
                if let Some(blocks) = at.and_then(|at| page_blocks.get_mut(at)) {
                    blocks.push(window.first_index + Len::<Flow>::of(local));
                }
            }
        }
        self.order = window.order;
        self.first_index = window.first_index;
        self.pages = window.pages;
        self.ends = window.ends;
        self.page_blocks = page_blocks;
        self
    }

    /// The place of a block in the flow of the document, whether or not the
    /// window carries it.
    #[must_use]
    pub fn index_of(&self, block: &TreeID) -> Option<Pos<Flow>> {
        self.order.get(block).copied()
    }

    /// The block at a place in the flow, when the window carries it.
    #[must_use]
    pub fn block(&self, index: Pos<Flow>) -> Option<&BlockLayout> {
        if index < self.first_index {
            return None;
        }
        self.layout
            .blocks
            .get(index.len_from(self.first_index).to_usize())
    }

    /// The blocks the window carries, each with its place in the flow.
    pub fn window_blocks(&self) -> impl DoubleEndedIterator<Item = (Pos<Flow>, &BlockLayout)> {
        let first = self.first_index;
        self.layout
            .blocks
            .iter()
            .enumerate()
            .map(move |(local, block)| (first + Len::<Flow>::of(local), block))
    }

    /// How many blocks the document holds, carried or not.
    #[must_use]
    pub fn block_count(&self) -> Len<Flow> {
        Len::<Flow>::of(self.order.len())
    }

    /// Whether the window carries a block.
    #[must_use]
    pub fn carries(&self, block: &TreeID) -> bool {
        self.index_of(block)
            .and_then(|index| self.block(index))
            .is_some()
    }

    /// The pages the window carries.
    #[must_use]
    pub fn pages(&self) -> Span<Page> {
        self.pages
    }

    /// The two ends of the text of the document.
    #[must_use]
    pub fn ends(&self) -> Option<TextEnds> {
        self.ends
    }

    /// The indices of the blocks a page shows, in flow order. Empty for a
    /// page the window does not carry.
    #[must_use]
    pub fn blocks_on(&self, page: Pos<Page>) -> &[Pos<Flow>] {
        page_offset(self.pages.start, page)
            .and_then(|at| self.page_blocks.get(at))
            .map_or(&[], Vec::as_slice)
    }
}

/// The place of `page` in a window that starts at `first`, `None` before it.
fn page_offset(first: Pos<Page>, page: Pos<Page>) -> Option<Pos<WindowPage>> {
    (page >= first).then(|| page.len_from(first).as_axis::<WindowPage>().as_end())
}

/// Every block of `blocks`, by its place in the flow.
#[must_use]
pub fn order_of(blocks: &[BlockLayout]) -> HashMap<TreeID, Pos<Flow>> {
    blocks
        .iter()
        .enumerate()
        .map(|(index, block)| (block.block_id, Pos::<Flow>::from_usize(index)))
        .collect()
}

/// The first and the last block holding text, from blocks in flow order,
/// each with the length of its text when it has one.
///
/// It reads from both ends, so a document whose ends hold text answers at
/// once.
pub fn text_ends<I>(blocks: I) -> Option<TextEnds>
where
    I: DoubleEndedIterator<Item = (TreeID, Option<Len<RunChar>>)> + Clone,
{
    let first = blocks.clone().find_map(|(id, len)| len.map(|_| id))?;
    let edges = (blocks.clone().next()?.0, blocks.clone().next_back()?.0);
    let (last, last_len) = blocks.rev().find_map(|(id, len)| Some((id, len?)))?;
    Some(TextEnds {
        first,
        last,
        last_len,
        edges,
    })
}

/// A table as the view draws it: where each cell sits, and the text it holds
/// (`features/ambre-spec-prose-tables.md section 3`).
///
/// A merged region is one cell here, anchored at its top-left cell and as wide
/// and tall as the rectangle it covers. A covered cell is absent, so it is
/// neither measured nor painted (`PROSE-FEAT-048`, `PROSE-UI-147`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableShape {
    /// The top of each row from the table's top, and the bottom of the last.
    pub row_tops: IdxVec<Row, Px<Doc>>,
    /// Where the table may be cut across pages, from its top, ending with
    /// its bottom: the lines the page cuts count (`PROSE-FEAT-369`).
    pub break_tops: Vec<Px<Doc>>,
    pub cells: IdxVec<ShapeCell, CellShape>,
    /// The left edge of each column from the left of the text column, and
    /// the right edge of the last.
    pub col_x: IdxVec<Col, Px<Doc>>,
    /// Where the table sits in the text column (`PROSE-FEAT-421`).
    pub place: crate::message::TablePlace,
    /// The top rows that repeat on each page the table runs onto
    /// (`PROSE-FEAT-416`).
    pub header_rows: ambre_core::index::Len<Row>,
}

impl TableShape {
    /// The top of `row` from the table's top. The row past the last one
    /// answers the bottom of the table, and a row past that `None`.
    pub(crate) fn row_top(&self, row: Pos<Row>) -> Option<Px<Doc>> {
        self.row_tops.get(row).copied()
    }

    /// The height the header rows take, which each page the table runs
    /// onto draws again (`PROSE-UI-482`). Zero for a table with none. A
    /// head taller than half the body repeats nowhere. The page would hold
    /// little else, and a head the body cannot hold would never leave it.
    pub(crate) fn repeated_head(&self, body: Px<Doc>) -> Px<Doc> {
        let head = if self.header_rows.is_zero() {
            Px::<Doc>::ZERO
        } else {
            self.row_top(Pos::<Row>::ZERO + self.header_rows)
                .unwrap_or(Px::<Doc>::ZERO)
        };
        if head * 2.0 <= body {
            head
        } else {
            Px::<Doc>::ZERO
        }
    }
}

/// One picture as the layout placed it (`features/ambre-spec-prose-images.md
/// section 3`): its box in the text column, then its caption under it.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureShape {
    /// The address the view looks its samples up by, or `None` when the
    /// block spells none.
    pub address: Option<ambre_core::Validated<ambre_core::ContentHash>>,
    /// The alignment the document stores, which the alignment controls show
    /// while the picture is selected (`PROSE-UI-495`).
    pub align: crate::message::ImageAlign,
    /// The width of the text column the alignment places the box in.
    pub column: Px<Doc>,
    /// The left of the box from the left edge of the page's content, the
    /// block's indent included.
    pub x: Px<Doc>,
    /// The box, scaled down to the column when the stored width is wider
    /// (`PROSE-FEAT-317`).
    pub width: Px<Doc>,
    pub height: Px<Doc>,
    /// The alternative text, shaped to the box, which the placeholder
    /// carries (`PROSE-UI-146`). `None` when it is empty.
    pub alt: Option<ShapedRun>,
    /// The caption, shaped to the text width, or to the box when text runs
    /// beside it, drawn under the box. `None` when it is empty.
    pub caption: Option<ShapedRun>,
    /// Whether text runs beside the box in this layout (`PROSE-FEAT-537`).
    pub beside: TextBeside,
    /// The distance the document asks for between the box and that text.
    pub distance: ambre_core::PrintLength<ambre_core::Pt>,
}

/// Whether text runs beside a picture, as one layout places it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextBeside {
    /// The picture stands alone, as the document asks.
    #[default]
    Alone,
    Runs,
    /// The document asks for text beside the picture, and the picture leaves
    /// too little room for it (`PROSE-FEAT-538`).
    NoRoom,
}

/// One cell drawn, or one merged region drawn as a single cell.
#[derive(Clone, Debug, PartialEq)]
pub struct CellShape {
    /// The cell the text sits in: a region's top-left cell.
    pub cell: TreeID,
    pub x: Px<Doc>,
    pub width: Px<Doc>,
    /// The rows the cell spans.
    pub rows: Span<Row>,
    /// The columns the cell spans.
    pub cols: Span<Col>,
    /// The text blocks the cell holds, each with its top from the top of the
    /// padded box, before the vertical alignment moves them.
    pub blocks: IdxVec<CellBlock, (TreeID, Px<Doc>, ShapedRun)>,
    /// The height of that text, padding excluded: what the alignment places.
    pub content_height: Px<Doc>,
    pub style: CellStyle,
}
