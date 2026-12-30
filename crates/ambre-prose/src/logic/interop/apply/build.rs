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
        /// The drop cap the block's letter draws
        /// (`features/ambre-spec-prose-drop-caps.md section 3`).
        drop_cap: Option<crate::message::DropCap>,
        /// The named style the block carries (`PROSE-FEAT-020`).
        style: Option<crate::message::StyleId>,
        /// The paragraph properties the block sets of its own, written over
        /// those of its named style.
        paragraph: crate::message::ParagraphStyle,
    },
    Table {
        parent: Parent,
        rows: Len<Row>,
        cols: Len<Col>,
        /// The width of each column, or none for the default width.
        widths: Vec<ambre_core::PrintLength<ambre_core::Pt>>,
        /// Whether the table draws lines between its cells.
        rules: ambre_prose_form::TableRules,
        /// The height each row keeps at least, row for row (`PROSE-IO-171`).
        heights: Vec<Option<ambre_core::PrintLength<ambre_core::Pt>>>,
        /// Whether each row moves to the next page whole (`PROSE-IO-172`).
        whole: Vec<ambre_prose_form::RowSplit>,
        /// The border each cell of the source draws, cell for cell.
        borders: Vec<Vec<Option<ambre_prose_form::CellBorder>>>,
        /// The fill of each cell of the source, cell for cell
        /// (`PROSE-IO-186`).
        fills: Vec<Vec<Option<ambre_core::Rgb>>>,
        /// The rows that lead the table as its header (`PROSE-IO-182`).
        headers: Len<Row>,
        /// Where the table sits in the text column (`PROSE-IO-183`).
        place: crate::message::TablePlace,
    },
    /// A section break, with the settings the file gives its section
    /// (`PROSE-IO-215`).
    Section {
        parent: Parent,
        section: Box<ambre_prose_form::IrSection>,
    },
    /// A picture whose address the media flow gave (`PROSE-FEAT-319`).
    Image {
        parent: Parent,
        address: ambre_core::Validated<ambre_core::ContentHash>,
        alt: ambre_core::Validated<ambre_core::AltText>,
        caption: ambre_core::Validated<ambre_core::Caption>,
        size: crate::message::DisplaySize,
        align: crate::message::ImageAlign,
        wrap: ambre_prose_form::IrImageWrap,
        /// The picture's left indent: the first line of its paragraph.
        indent: ambre_core::PrintLength<ambre_core::Pt>,
        /// The room its line sets above it (`PROSE-IO-163`).
        room: ambre_core::PrintLength<ambre_core::Pt>,
    },
}

impl ImportOp {
    pub(super) fn parent(&self) -> Parent {
        match self {
            Self::Block { parent, .. }
            | Self::Table { parent, .. }
            | Self::Section { parent, .. }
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
        ImportOp::Section { .. } => Some(BlockType::SectionBreak),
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
                format,
                drop_cap,
            } => {
                // A title or a quote the form flags is a look lost, and named
                // (`PROSE-IO-087`).
                if *styled == OwnStyle::Styled {
                    self.warnings
                        .unsupported(crate::message::UnsupportedFeature::ParagraphFormatting);
                }
                let index = self.push(ops, parent, BlockInit::Paragraph, runs);
                let named = self.styles.paragraph(style.as_ref());
                if let Some(ImportOp::Block {
                    tabs: held,
                    drop_cap: cap,
                    style: carried,
                    paragraph,
                    ..
                }) = ops.get_mut(index.to_usize())
                {
                    held.clone_from(tabs);
                    cap.clone_from(drop_cap);
                    *carried = named;
                    *paragraph = super::styles::paragraph_of(format);
                }
            }
            IrBlock::Heading {
                style,
                level,
                runs,
                format,
            } => {
                let level = level.clamped();
                let index = self.push(ops, parent, BlockInit::Heading { level }, runs);
                let named = self.styles.paragraph(style.as_ref());
                if let Some(ImportOp::Block {
                    style: carried,
                    paragraph,
                    ..
                }) = ops.get_mut(index.to_usize())
                {
                    *carried = named;
                    // A heading keeps the format it sets of its own, as a
                    // paragraph does (`PROSE-IO-162`).
                    *paragraph = super::styles::paragraph_of(format);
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
            IrBlock::SectionBreak(section) => ops.push(ImportOp::Section {
                parent,
                section: section.clone(),
            }),
            IrBlock::ListItem {
                style,
                runs,
                children,
                format,
                marker,
                paragraph_style,
            } => {
                let init = BlockInit::ListItem {
                    style: list_style(*style),
                };
                let index = self.push(ops, parent, init, runs);
                let named = self.styles.item(paragraph_style.as_ref());
                // The item keeps its paragraph's own spacing and line
                // spacing, as a paragraph does, and the style it names
                // (`PROSE-STYLE-082`).
                if let Some(ImportOp::Block {
                    paragraph,
                    style: carried,
                    ..
                }) = ops.get_mut(index.to_usize())
                {
                    *carried = named;
                    *paragraph = crate::message::ParagraphStyle {
                        list_marker: *marker,
                        ..super::styles::paragraph_of(format)
                    };
                }
                let mut inner = chain.to_vec();
                inner.push(Parent::Op(index));
                for child in children {
                    self.place(ops, child, &inner);
                }
            }
            IrBlock::Table {
                rows,
                columns,
                rules,
                place,
                ..
            } => {
                let cols = rows.iter().map(|row| row.cells.len()).max().unwrap_or(0);
                if rows.is_empty() || cols == 0 {
                    return;
                }
                let table = Pos::<Op>::from_usize(ops.len());
                ops.push(ImportOp::Table {
                    parent,
                    rows: Len::<Row>::of(rows.len()),
                    cols: Len::<Col>::of(cols),
                    rules: *rules,
                    heights: rows.iter().map(|row| row.min_height).collect(),
                    whole: rows.iter().map(|row| row.cant_split).collect(),
                    borders: rows
                        .iter()
                        .map(|row| row.cells.iter().map(|cell| cell.border).collect())
                        .collect(),
                    fills: rows
                        .iter()
                        .map(|row| row.cells.iter().map(|cell| cell.fill).collect())
                        .collect(),
                    // A header row below a body row is a body row, as a
                    // count of top rows holds them.
                    headers: Len::<Row>::of(
                        rows.iter()
                            .take_while(|row| row.role == ambre_prose_form::RowRole::Header)
                            .count(),
                    ),
                    place: match place {
                        ambre_prose_form::TablePlace::Left => crate::message::TablePlace::Left,
                        ambre_prose_form::TablePlace::Centre => crate::message::TablePlace::Centre,
                        ambre_prose_form::TablePlace::Right => crate::message::TablePlace::Right,
                    },
                    widths: if columns.len() == cols {
                        columns.clone()
                    } else {
                        Vec::new()
                    },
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
                    wrap: image.wrap,
                    indent: image.indent,
                    room: image.room,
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
        let mut marked = Vec::with_capacity(runs.len());
        for run in runs {
            marked.push(self.marked_of(run));
            // A footnote call follows the text it ends: one carrier marked
            // with the note's id (`PROSE-IO-169`).
            if let Some(ordinal) = run.footnote_ref
                && let Some(note) = self.styles.notes.iter().find(|n| n.ordinal == ordinal)
            {
                marked.push(MarkedRun {
                    text: document::CARRIER.to_string(),
                    marks: vec![(
                        MarkRoot::Footnote.key(),
                        LoroValue::from(note.id.to_hyphenated()),
                    )],
                });
            }
        }
        let runs = marked;
        ops.push(ImportOp::Block {
            parent,
            init,
            runs,
            tabs: Vec::new(),
            drop_cap: None,
            style: None,
            paragraph: crate::message::ParagraphStyle::default(),
        });
        index
    }

    /// The marks a run of the form writes: the formatting it carries, the link,
    /// and the threads and the suggestions it lies under (`PROSE-IO-060`). A
    /// footnote call lands as a carrier beside it (`PROSE-IO-169`).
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
        // A family Ambre ships no face of the same widths for keeps its name
        // and shows in another face (`PROSE-IO-150`).
        if run
            .look
            .font_family
            .as_ref()
            .is_some_and(ambre_core::FontFamily::is_approximated)
        {
            self.warnings
                .approximated(crate::message::UnsupportedFeature::FontFamily);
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

/// A cell stores a look the form carries no field for: a padding or a
/// vertical alignment (`PROSE-IO-004`). Its edges leave in its border
/// (`PROSE-IO-180`), and its fill in its own field (`PROSE-IO-186`).
pub(super) fn cell_styled(tree: &loro::LoroTree, cell: &TreeID) -> bool {
    document::attrs_read(tree, cell).is_some_and(|attrs| {
        [document::AttrKey::Padding, document::AttrKey::VAlign]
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
        IrBlock::SectionBreak(_) => BlockType::SectionBreak,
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
        BlockType::SectionBreak => LiftedBlock::SectionBreak,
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
    // A run turns a property on, or turns off that of its style
    // (`PROSE-IO-161`).
    let turned = [
        (run.bold.map(ambre_core::Flag::as_bool), MarkRoot::Bold),
        (run.italic.map(ambre_core::Flag::as_bool), MarkRoot::Italic),
        (
            run.underline.map(ambre_core::Flag::as_bool),
            MarkRoot::Underline,
        ),
        (
            run.strikethrough.map(ambre_core::Flag::as_bool),
            MarkRoot::Strike,
        ),
    ];
    let turned = turned.into_iter().filter_map(|(on, root)| match on? {
        true => Some(root),
        false => root.off(),
    });
    let flags = [
        (run.casing.as_bool(), MarkRoot::Caps),
        (run.superscript.as_bool(), MarkRoot::Superscript),
        (run.subscript.as_bool(), MarkRoot::Subscript),
        (run.code.as_bool(), MarkRoot::Code),
    ];
    // A flag is stored as the empty string, the one spelling of "present"
    // a typed mark and a paste write (`PROSE-008`).
    let flags = flags
        .into_iter()
        .filter_map(|(on, root)| on.then_some(root));
    for root in turned.chain(flags) {
        marks.push((root.key(), LoroValue::from("")));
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
