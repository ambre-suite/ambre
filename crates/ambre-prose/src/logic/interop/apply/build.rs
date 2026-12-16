//! The builder: a form in, a list of block operations out, in tree order
//! with the parent before the child (`PROSE-IO-050`). It lifts a block the
//! tree refuses to the nearest parent that takes it (`PROSE-IO-026`). It
//! reads no document and writes none (`PROSE-IO-055`).

use super::styles::ImportStyles;
use super::walk::image_align;
use crate::logic::document;
use crate::logic::document::mark::MarkRoot;
use crate::logic::interop::{
    IrBlock, IrChange, IrListStyle, IrLook, IrOrderedStyle, IrRun, IrThread, OwnStyle, ProseIr,
    Warnings,
};
use crate::logic::text::MarkedRun;
use crate::message::SuggestionKind;
use crate::message::{BlockInit, BlockType, DroppedElement, LiftedBlock, ListStyle, OrderedStyle};
use crate::{logic::document::comment, logic::document::suggest};
use ambre_bus::app::grid::{CellPos, Col, Row};
use ambre_core::Flag as _;
use ambre_core::id::{Comment, Id, Suggestion};
use ambre_core::index::{Axis, Len, Pos};
use loro::{LoroValue, TreeID};

/// The place of one operation in the list an import builds. A later
/// operation names its parent by it, before any block exists.
#[derive(PartialEq, Eq)]
pub enum Op {}

impl Axis for Op {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Op");
}

/// Where an operation's block goes. It sits at the root, under a block an
/// earlier operation minted, or in a cell of a table one minted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::logic) enum Parent {
    Root,
    Op(Pos<Op>),
    Cell { table: Pos<Op>, at: CellPos },
}

/// One write of an import. An operation names its parent by the index of the
/// operation that minted it, so the list is built before any block exists.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::logic) enum ImportOp {
    Block {
        parent: Parent,
        init: BlockInit,
        runs: Vec<MarkedRun>,
        /// The tab stops the block carries (`PROSE-FEAT-353`).
        tabs: Vec<crate::message::TabStop>,
        /// The named style the block carries (`PROSE-FEAT-020`).
        style: Option<crate::message::StyleId>,
    },
    Table {
        parent: Parent,
        rows: Len<Row>,
        cols: Len<Col>,
    },
    /// A picture whose address the media flow gave (`PROSE-FEAT-319`).
    Image {
        parent: Parent,
        address: ambre_core::Validated<ambre_core::ContentHash>,
        alt: ambre_core::Validated<ambre_core::AltText>,
        caption: ambre_core::Validated<ambre_core::Caption>,
        size: crate::message::DisplaySize,
        align: crate::message::ImageAlign,
    },
}

impl ImportOp {
    pub(super) fn parent(&self) -> Parent {
        match self {
            Self::Block { parent, .. }
            | Self::Table { parent, .. }
            | Self::Image { parent, .. } => *parent,
        }
    }

    /// Drop the text of an operation already written: the document holds
    /// it, and the running import keeps only the list's shape. The list would
    /// otherwise hold a second copy of the file's text until the import ends.
    pub(super) fn release(&mut self) {
        if let Self::Block { runs, .. } = self {
            drop(std::mem::take(runs));
        }
    }
}

/// The type an operation mints, for the nesting check.
pub(super) fn op_type(ops: &[ImportOp], index: Pos<Op>) -> Option<BlockType> {
    match ops.get(index.to_usize())? {
        ImportOp::Block { init, .. } => Some(init.block_type()),
        ImportOp::Table { .. } => Some(BlockType::Table),
        ImportOp::Image { .. } => Some(BlockType::Image),
    }
}

/// The type a parent is, for the nesting check. The root is `None`.
fn parent_type(ops: &[ImportOp], parent: Parent) -> Option<BlockType> {
    match parent {
        Parent::Root => None,
        Parent::Op(index) => op_type(ops, index),
        Parent::Cell { .. } => Some(BlockType::TableCell),
    }
}

pub(super) fn accepts(ops: &[ImportOp], parent: Parent, child: BlockType) -> bool {
    match parent_type(ops, parent) {
        None => child.accepted_at_root(),
        Some(parent) => parent.accepts(child),
    }
}

/// The document's id of each thread and each suggestion of a form, minted
/// before the build, so the builder marks the runs and mints nothing.
#[derive(Debug, Default)]
pub(in crate::logic) struct ImportIds {
    pub(in crate::logic) threads: Vec<Id<Comment>>,
    pub(in crate::logic) suggestions: Vec<Id<Suggestion>>,
}

impl ImportIds {
    fn thread(&self, at: Pos<IrThread>) -> Option<&Id<Comment>> {
        self.threads.get(at.to_usize())
    }

    fn suggestion(&self, at: Option<Pos<IrChange>>) -> Option<&Id<Suggestion>> {
        self.suggestions.get(at?.to_usize())
    }
}

/// Build the operations of a form, in tree order (`PROSE-IO-050`). The
/// builder reads no document (`PROSE-IO-055`). Without `ids`, the session
/// has no identity to stamp an annotation with: each comment and suggestion
/// is dropped and reported, and its text kept.
pub(in crate::logic) fn build(
    ir: &ProseIr,
    ids: Option<&ImportIds>,
    styles: &ImportStyles,
    warnings: &mut Warnings,
) -> Vec<ImportOp> {
    let mut ops = Vec::new();
    let mut builder = Builder {
        ids,
        styles,
        warnings,
    };
    for block in &ir.blocks {
        builder.place(&mut ops, block, &[Parent::Root]);
    }
    ops
}

/// What the builder reads beside the form: the minted ids, the styles the
/// document will hold, and where it reports.
struct Builder<'a, 'w> {
    ids: Option<&'a ImportIds>,
    styles: &'a ImportStyles,
    warnings: &'w mut Warnings,
}

impl Builder<'_, '_> {
    /// Place `block` under the last parent of `chain`, or the nearest one up the
    /// chain that takes it. A lift is reported (`PROSE-IO-052`).
    fn place(&mut self, ops: &mut Vec<ImportOp>, block: &IrBlock, chain: &[Parent]) {
        let warnings = &mut *self.warnings;
        let kind = ir_type(block);
        let mut depth = chain.len();
        while depth > 1
            && chain
                .get(depth - 1)
                .is_some_and(|&p| !accepts(ops, p, kind))
        {
            depth -= 1;
        }
        if depth < chain.len() {
            warnings.lifted(lifted_block(kind));
        }
        // The walk always seeds `chain` with the root, so it is never empty.
        let chain = chain.get(..depth).unwrap_or_default();
        let Some(&parent) = chain.last() else {
            return;
        };
        match block {
            IrBlock::Paragraph {
                style,
                styled,
                runs,
                tabs,
            } => {
                // The form carries the flag and none of the values, so the
                // look is lost and named (`PROSE-IO-087`).
                if *styled == OwnStyle::Styled {
                    self.warnings
                        .unsupported(crate::message::UnsupportedFeature::ParagraphFormatting);
                }
                let index = self.push(ops, parent, BlockInit::Paragraph, runs);
                let named = self.styles.paragraph(style.as_ref());
                if let Some(ImportOp::Block {
                    tabs: held,
                    style: carried,
                    ..
                }) = ops.get_mut(index.to_usize())
                {
                    held.clone_from(tabs);
                    *carried = named;
                }
            }
            IrBlock::Heading { style, level, runs } => {
                let level = level.clamped();
                let index = self.push(ops, parent, BlockInit::Heading { level }, runs);
                let named = self.styles.paragraph(style.as_ref());
                if let Some(ImportOp::Block { style: carried, .. }) = ops.get_mut(index.to_usize())
                {
                    *carried = named;
                }
            }
            IrBlock::CodeBlock { lang, text } => {
                let init = BlockInit::CodeBlock { lang: lang.clone() };
                self.push(ops, parent, init, &[IrRun::plain(text.clone())]);
            }
            IrBlock::HRule => {
                self.push(ops, parent, BlockInit::HRule, &[]);
            }
            IrBlock::PageBreak => {
                self.push(ops, parent, BlockInit::PageBreak, &[]);
            }
            IrBlock::ListItem {
                style,
                runs,
                children,
            } => {
                let init = BlockInit::ListItem {
                    style: list_style(*style),
                };
                let index = self.push(ops, parent, init, runs);
                let mut inner = chain.to_vec();
                inner.push(Parent::Op(index));
                for child in children {
                    self.place(ops, child, &inner);
                }
            }
            IrBlock::Table { rows, .. } => {
                let cols = rows.iter().map(|row| row.cells.len()).max().unwrap_or(0);
                if rows.is_empty() || cols == 0 {
                    return;
                }
                let table = Pos::<Op>::from_usize(ops.len());
                ops.push(ImportOp::Table {
                    parent,
                    rows: Len::<Row>::of(rows.len()),
                    cols: Len::<Col>::of(cols),
                });
                for (row, cells) in rows.iter().enumerate() {
                    for (col, cell) in cells.cells.iter().enumerate() {
                        if cell.styled == OwnStyle::Styled {
                            self.warnings
                                .unsupported(crate::message::UnsupportedFeature::CellFormatting);
                        }
                        let at =
                            CellPos::new(Pos::<Row>::from_usize(row), Pos::<Col>::from_usize(col));
                        let mut inner = chain.to_vec();
                        inner.push(Parent::Cell { table, at });
                        for child in &cell.blocks {
                            self.place(ops, child, &inner);
                        }
                    }
                }
            }
            // A picture lands once the media flow gave its address. One
            // whose bytes no upload stored is named, never written
            // (`PROSE-FEAT-319`).
            IrBlock::Image(image) => match &image.address {
                Some(address) => ops.push(ImportOp::Image {
                    parent,
                    address: address.clone(),
                    alt: image.alt.clone(),
                    caption: image.caption.clone(),
                    size: display_of(image),
                    align: image_align(image.align),
                }),
                None => self.warnings.dropped(DroppedElement::Image),
            },
            // A table of contents is a block of the document's own.
            IrBlock::Toc => self.warnings.dropped(DroppedElement::TableOfContents),
        }
    }

    fn push(
        &mut self,
        ops: &mut Vec<ImportOp>,
        parent: Parent,
        init: BlockInit,
        runs: &[IrRun],
    ) -> Pos<Op> {
        let index = Pos::<Op>::from_usize(ops.len());
        let runs = runs.iter().map(|run| self.marked_of(run)).collect();
        ops.push(ImportOp::Block {
            parent,
            init,
            runs,
            tabs: Vec::new(),
            style: None,
        });
        index
    }

    /// The marks a run of the form writes: the formatting it carries, the link,
    /// and the threads and the suggestions it lies under (`PROSE-IO-060`). A
    /// footnote call is not built on import, so it is reported and its text
    /// kept.
    fn marked_of(&mut self, run: &IrRun) -> MarkedRun {
        let mut marked = marked_of(run);
        // A run under a character style of the file names it. It sheds each
        // mark the style sets to the same value, so an edit of the style
        // reaches it (`PROSE-IO-138`).
        if let Some(style) = self.styles.character(run.style.as_ref()) {
            marked
                .marks
                .retain(|(key, value)| !self.styles.sets(&style, key, value));
            marked
                .marks
                .push((MarkRoot::CharStyle.key(), LoroValue::from(style.as_str())));
        }
        // A look value the paste check refuses is a look lost, and named.
        if run.styled == OwnStyle::Styled || look_refused(&run.look) {
            self.warnings
                .unsupported(crate::message::UnsupportedFeature::Styling);
        }
        if run.footnote_ref.is_some() {
            self.warnings.dropped(DroppedElement::Footnote);
        }
        let Some(ids) = self.ids else {
            if !run.comments.is_empty() {
                self.warnings
                    .unsupported(crate::message::UnsupportedFeature::Comment);
            }
            if run.insertion.is_some() || run.deletion.is_some() {
                self.warnings
                    .unsupported(crate::message::UnsupportedFeature::Suggestion);
            }
            return marked;
        };
        for thread in run.comments.iter().filter_map(|at| ids.thread(*at)) {
            marked.marks.push((
                comment::mark_key(thread),
                LoroValue::from(thread.to_hyphenated()),
            ));
        }
        let changes = [
            (SuggestionKind::Insertion, ids.suggestion(run.insertion)),
            (SuggestionKind::Deletion, ids.suggestion(run.deletion)),
        ];
        for (kind, id) in changes {
            if let Some(id) = id {
                marked.marks.push((
                    suggest::mark_key(kind, id),
                    LoroValue::from(id.to_hyphenated()),
                ));
            }
        }
        marked
    }
}

/// A cell stores a look of its own: a fill, a border, a padding or a
/// vertical alignment (`PROSE-IO-004`).
pub(super) fn cell_styled(tree: &loro::LoroTree, cell: &TreeID) -> bool {
    document::attrs_read(tree, cell).is_some_and(|attrs| {
        [
            document::AttrKey::CellBg,
            document::AttrKey::EdgeTop,
            document::AttrKey::EdgeBottom,
            document::AttrKey::EdgeLeft,
            document::AttrKey::EdgeRight,
            document::AttrKey::Padding,
            document::AttrKey::VAlign,
        ]
        .iter()
        .any(|key| attrs.contains(*key))
    })
}

/// The display size the document stores for a picture of the form. It is
/// the size in points at 96 pixels an inch, or one pixel square when the
/// file gave none. A clamp holds it to the display bound (`PROSE-FEAT-059`).
fn display_of(image: &ambre_prose_form::IrImage) -> crate::message::DisplaySize {
    let px = |pt: ambre_core::PrintLength<ambre_core::Pt>| {
        ambre_core::Px::<ambre_core::Doc>::new(pt.get() * 96.0 / 72.0)
    };
    let size = ambre_core::Size::new(px(image.width), px(image.height));
    crate::logic::document::picture::clamp_display(size).unwrap_or(ambre_core::Size::new(
        ambre_core::Px::new(1.0),
        ambre_core::Px::new(1.0),
    ))
}

fn ir_type(block: &IrBlock) -> BlockType {
    match block {
        IrBlock::Paragraph { .. } => BlockType::Paragraph,
        IrBlock::Heading { .. } => BlockType::Heading,
        IrBlock::ListItem { .. } => BlockType::ListItem,
        IrBlock::Table { .. } => BlockType::Table,
        IrBlock::CodeBlock { .. } => BlockType::CodeBlock,
        IrBlock::Image { .. } => BlockType::Image,
        IrBlock::PageBreak => BlockType::PageBreak,
        IrBlock::HRule => BlockType::HRule,
        IrBlock::Toc => BlockType::Toc,
    }
}

fn lifted_block(kind: BlockType) -> LiftedBlock {
    match kind {
        BlockType::Paragraph => LiftedBlock::Paragraph,
        BlockType::Heading => LiftedBlock::Heading,
        BlockType::ListItem => LiftedBlock::ListItem,
        BlockType::Table | BlockType::TableRow | BlockType::TableCell => LiftedBlock::Table,
        BlockType::CodeBlock => LiftedBlock::CodeBlock,
        BlockType::Image => LiftedBlock::Image,
        BlockType::PageBreak => LiftedBlock::PageBreak,
        BlockType::HRule => LiftedBlock::Rule,
        BlockType::Toc => LiftedBlock::TableOfContents,
    }
}

fn list_style(style: IrListStyle) -> ListStyle {
    match style {
        IrListStyle::Bullet => ListStyle::Bullet,
        IrListStyle::Todo(done) => ListStyle::Todo(done),
        IrListStyle::Ordered(ordered) => ListStyle::Ordered(match ordered {
            IrOrderedStyle::Decimal => OrderedStyle::Decimal,
            IrOrderedStyle::LowerAlpha => OrderedStyle::LowerAlpha,
            IrOrderedStyle::UpperAlpha => OrderedStyle::UpperAlpha,
            IrOrderedStyle::LowerRoman => OrderedStyle::LowerRoman,
            IrOrderedStyle::UpperRoman => OrderedStyle::UpperRoman,
        }),
    }
}

/// The marks a run of the form writes: the formatting it carries, and the
/// link. An anchor a reader cannot carry is never written.
pub(super) fn marked_of(run: &IrRun) -> MarkedRun {
    let mut marks = Vec::new();
    let flags = [
        (run.bold.as_bool(), MarkRoot::Bold),
        (run.italic.as_bool(), MarkRoot::Italic),
        (run.underline.as_bool(), MarkRoot::Underline),
        (run.strikethrough.as_bool(), MarkRoot::Strike),
        (run.superscript.as_bool(), MarkRoot::Superscript),
        (run.subscript.as_bool(), MarkRoot::Subscript),
        (run.code.as_bool(), MarkRoot::Code),
    ];
    // A flag is stored as the empty string, the one spelling of "present"
    // a typed mark and a paste write (`PROSE-008`).
    for (on, key) in flags {
        if on {
            marks.push((key.key(), LoroValue::from("")));
        }
    }
    if let Some(url) = &run.link {
        marks.push((MarkRoot::Link.key(), LoroValue::from(url.as_str())));
    }
    marks.extend(look_marks(&run.look));
    MarkedRun {
        text: run
            .text
            .chars()
            .filter(|&c| crate::logic::document::body_keeps(c))
            .collect(),
        marks,
    }
}

/// The marks the look of a run writes, each checked as a paste checks it.
/// A file is hostile input, so the reader that filled the look proves
/// nothing. An import and a paste of one page write the same values
/// (`PROSE-IO-025`).
fn look_marks(look: &IrLook) -> Vec<(crate::message::MarkKey, LoroValue)> {
    let spelled = [
        (
            MarkRoot::Ink,
            look.color
                .map(crate::logic::document::mark::canonical_color),
        ),
        (
            MarkRoot::Highlight,
            look.background
                .map(crate::logic::document::mark::canonical_color),
        ),
        (
            MarkRoot::FontSize,
            look.font_size
                .map(crate::logic::document::mark::canonical_number),
        ),
        (
            MarkRoot::FontFamily,
            look.font_family.as_ref().map(|f| f.label().to_owned()),
        ),
    ];
    spelled
        .into_iter()
        .filter_map(|(root, raw)| {
            let value = crate::logic::clipboard::pasted(root, Some(raw?.as_str()))?;
            Some((root.key(), LoroValue::from(value.as_str())))
        })
        .collect()
}

/// Whether the paste check refuses a value the look carries.
fn look_refused(look: &IrLook) -> bool {
    let carried = [
        look.color.is_some(),
        look.background.is_some(),
        look.font_size.is_some(),
        look.font_family.is_some(),
    ];
    look_marks(look).len() < carried.into_iter().filter(|on| *on).count()
}
