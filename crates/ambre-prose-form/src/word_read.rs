//! The Word reader's half of the mapping: the Word model into Prose's
//! intermediate form (`4-Prose/features/ambre-spec-prose-import-export.md
//! section 3`). It runs in the Office converter module.
//!
//! The codec reads the package into the model and a report
//! (`ambre_docx::read`). This half maps the model onto the form, carries the
//! report entry by entry, and reports what the form holds no place for. It
//! emits no command and sees no document (`PROSE-IO-009`). It runs nothing
//! the file carries: the model holds no macro, and the module never read its
//! bytes (`PROSE-IO-024`, `PROSE-IO-071`).
//!
//! A tracked change becomes a suggestion and a comment becomes a thread,
//! each on the runs it covers, never plain text (`PROSE-IO-060`).

use crate::{IrBand, IrBandPart};
use std::collections::{BTreeMap, BTreeSet};

use ambre_core::Bounded;
use ambre_core::index::Pos;
use ambre_core::{
    Alpha, Authored, FontFamily, Instant, Ordinal, Slant, Strikethrough, ThreadState, Underline,
    Validated,
};
use ambre_docx::WordConstruct;
use ambre_docx::model::WordDate;
use ambre_docx::model::{
    Alignment, Block, BreakKind, CommentMarker, CommentState, Inline, LinkTarget, ListDepth,
    ListKind, NoteKind, NoteMarker, NumberFormat, Paragraph, ParagraphRole, RevisionKind,
    RevisionMarker, Run, Table, VerticalPosition, WordId,
};
use ambre_docx::{WordDocument, WordReport};

use crate::zone::Zone;
use crate::{
    Banding, FootnoteCall, FormConstruct, FormOutcome, FormReport, IrBlock, IrChange, IrComment,
    IrFootnote, IrImage, IrImageAlign, IrImageBytes, IrListStyle, IrLook, IrMeta, IrOrderedStyle,
    IrReply, IrRun, IrStyles, IrSuggestion, IrTableCell, IrTableRow, IrThread, Merging, OwnStyle,
    Paging, ProseIr, StoredLevel, Subscript, SuggestionKind, Superscript, UnsupportedFeature,
};
use ambre_core::Flag as _;
use ambre_core::{Count, NarrowCount};

/// The comment threads open at one place of the walk, counted.
enum OpenThreads {}

impl NarrowCount for OpenThreads {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("OpenThreadCount");
}

/// The most threads open at once. Each run carries the threads open over
/// it. A file that opens many threads and closes none would copy them all
/// into every run (`W304`). Word nests a handful. A start past the bound
/// leaves its thread without an anchor, and the report names it.
const MAX_OPEN_THREADS: Count<OpenThreads> = Count::new(16);

/// Map a Word model onto the form, and report what the reader and the
/// mapping lost.
#[must_use]
///
/// A date Word wrote as a wall time alone is read in `zone`, the zone of
/// the importing session. It is reported approximated, since Word may have
/// written it in another (`PROSE-IO-084`).
pub fn read_document(
    document: &WordDocument,
    report: &WordReport,
    zone: &Zone,
) -> (ProseIr, FormReport) {
    let mut warnings = FormReport::default();
    for entry in report.entries() {
        let outcome = match entry.outcome {
            ambre_docx::Outcome::Carried => FormOutcome::Carried,
            ambre_docx::Outcome::Approximated => FormOutcome::Approximated,
            ambre_docx::Outcome::Dropped => FormOutcome::Dropped,
        };
        warnings.record(
            FormConstruct::Word(entry.construct),
            outcome,
            ambre_core::Count::new(entry.count.get()),
        );
    }
    let mut reader = Reader {
        zone,
        document,
        warnings,
        threads: BTreeMap::new(),
        suggestions: BTreeMap::new(),
        notes: BTreeMap::new(),
        ir_suggestions: Vec::new(),
        open: Vec::new(),
        default_line: document.default_paragraph.line,
        style_formats: style_formats(&document.styles),
        text_width: document
            .page
            .map(|page| page.width - page.margins.left - page.margins.right)
            .filter(|width| width.is_finite() && *width > ambre_core::PrintLength::ZERO),
    };
    reader.number_notes(document);
    let comments = reader.threads(document);
    let blocks = reader.blocks(&document.body);
    let footnotes = reader.footnotes(document);
    let ir = ProseIr {
        meta: IrMeta {
            title: document.title.clone(),
            paged: if document.page.is_some() {
                Paging::Paged
            } else {
                Paging::Flow
            },
            bands: if document.header.is_some() || document.footer.is_some() {
                Banding::Banded
            } else {
                Banding::Bare
            },
            page: document.page,
            header: document
                .header
                .as_deref()
                .map(|blocks| band(blocks, &mut reader.warnings)),
            footer: document
                .footer
                .as_deref()
                .map(|blocks| band(blocks, &mut reader.warnings)),
        },
        blocks,
        footnotes,
        comments,
        suggestions: std::mem::take(&mut reader.ir_suggestions),
        styles: IrStyles {
            named: document.styles.clone(),
            default_run: document.default_run.clone(),
            default_paragraph: document.default_paragraph,
        },
    };
    (ir, reader.warnings)
}

/// The note a call names: its ordinal, and whether Word calls it an endnote.
#[derive(Clone, Copy)]
struct NoteRef {
    ordinal: Ordinal<FootnoteCall>,
    kind: NoteKind,
}

struct Reader<'a> {
    zone: &'a Zone,
    /// The document read, for what a paragraph inherits of its styles.
    document: &'a WordDocument,
    warnings: FormReport,
    /// The thread each comment marker names: a reply's marker names its
    /// thread's.
    threads: BTreeMap<WordId<CommentMarker>, Pos<IrThread>>,
    /// The suggestion each tracked change becomes, by its Word id.
    suggestions: BTreeMap<WordId<RevisionMarker>, Pos<IrChange>>,
    /// The ordinal of each note, the footnotes first, then the endnotes.
    notes: BTreeMap<(NoteKindKey, WordId<NoteMarker>), NoteRef>,
    ir_suggestions: Vec<IrSuggestion>,
    /// The threads open at the point the walk stands. A Word comment may
    /// span paragraphs, so the set outlives one paragraph.
    open: Vec<Pos<IrThread>>,
    /// The line spacing of `w:docDefaults`, which a paragraph of no style
    /// and no spacing of its own takes.
    default_line: Option<ambre_docx::model::LineSpacing>,
    /// The format each paragraph style gives, each field its own or its
    /// nearest parent's.
    style_formats: BTreeMap<String, ambre_docx::model::ParagraphFormat>,
    /// The width between the margins of the page, which a table wider than
    /// it is fitted to.
    text_width: Option<ambre_core::PrintLength<ambre_core::Pt>>,
}

/// The format each paragraph style gives: each field its own, or its
/// nearest parent's.
fn style_formats(
    styles: &[ambre_docx::model::WordStyle],
) -> BTreeMap<String, ambre_docx::model::ParagraphFormat> {
    let by_id: BTreeMap<&str, &ambre_docx::model::WordStyle> = styles
        .iter()
        .map(|style| (style.id.as_str(), style))
        .collect();
    let mut out = BTreeMap::new();
    for style in styles {
        let mut format = ambre_docx::model::ParagraphFormat::default();
        let mut at = Some(style);
        let mut steps = 0;
        while let Some(current) = at {
            let set = current.paragraph;
            format.align = format.align.or(set.align);
            format.indent_left = format.indent_left.or(set.indent_left);
            format.indent_right = format.indent_right.or(set.indent_right);
            format.indent_first = format.indent_first.or(set.indent_first);
            format.space_before = format.space_before.or(set.space_before);
            format.space_after = format.space_after.or(set.space_after);
            format.keep_next = format.keep_next.or(set.keep_next);
            format.keep_lines = format.keep_lines.or(set.keep_lines);
            format.widow_control = format.widow_control.or(set.widow_control);
            format.line = format.line.or(set.line);
            steps += 1;
            if steps > 16 {
                break;
            }
            at = current
                .based_on
                .as_deref()
                .and_then(|parent| by_id.get(parent).copied());
        }
        out.insert(style.id.clone(), format);
    }
    out
}

/// The first ancestor of `id`, each comment on the way remembered in
/// `known`. A parent the document does not hold ends the climb. A loop of
/// parents ends at the first comment met twice, so each comment climbs once.
fn climb(
    parents: &BTreeMap<WordId<CommentMarker>, Option<WordId<CommentMarker>>>,
    known: &mut BTreeMap<WordId<CommentMarker>, WordId<CommentMarker>>,
    id: WordId<CommentMarker>,
) -> WordId<CommentMarker> {
    let mut path: Vec<WordId<CommentMarker>> = Vec::new();
    let mut seen: BTreeSet<WordId<CommentMarker>> = BTreeSet::new();
    let mut at = id;
    let root = loop {
        if let Some(root) = known.get(&at) {
            break *root;
        }
        if !seen.insert(at) {
            break at;
        }
        path.push(at);
        match parents.get(&at).copied().flatten() {
            Some(parent) if parents.contains_key(&parent) => at = parent,
            _ => break at,
        }
    };
    for step in path {
        known.insert(step, root);
    }
    root
}

/// A note kind as a map key: the model's kind derives no order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum NoteKindKey {
    Footnote,
    Endnote,
}

const fn note_key(kind: NoteKind) -> NoteKindKey {
    match kind {
        NoteKind::Footnote => NoteKindKey::Footnote,
        NoteKind::Endnote => NoteKindKey::Endnote,
    }
}

impl Reader<'_> {
    fn number_notes(&mut self, document: &WordDocument) {
        let notes = document
            .footnotes
            .iter()
            .map(|note| (NoteKind::Footnote, note.id))
            .chain(
                document
                    .endnotes
                    .iter()
                    .map(|note| (NoteKind::Endnote, note.id)),
            );
        for (position, (kind, id)) in notes.enumerate() {
            self.notes.insert(
                (note_key(kind), id),
                NoteRef {
                    ordinal: Ordinal::<FootnoteCall>::from_position(position),
                    kind,
                },
            );
        }
    }

    /// The threads of the document: each comment with no parent opens one,
    /// and each reply joins the thread of its first ancestor. A parent the
    /// document does not hold, or a loop of parents, opens a thread too.
    fn threads(&mut self, document: &WordDocument) -> Vec<IrComment> {
        let parents: BTreeMap<_, _> = document
            .comments
            .iter()
            .map(|comment| (comment.id, comment.parent))
            .collect();
        // The root each comment met so far climbs to. A chain of replies is
        // climbed once, not once per reply (`W305`).
        let mut root_of: BTreeMap<WordId<CommentMarker>, WordId<CommentMarker>> = BTreeMap::new();
        let mut threads: Vec<IrComment> = Vec::new();
        let mut roots: BTreeMap<WordId<CommentMarker>, Pos<IrThread>> = BTreeMap::new();
        for comment in &document.comments {
            let root = climb(&parents, &mut root_of, comment.id);
            let at = *roots.entry(root).or_insert_with(|| {
                threads.push(IrComment {
                    resolved: ThreadState::Open,
                    replies: Vec::new(),
                });
                Pos::<IrThread>::from_usize(threads.len() - 1)
            });
            self.threads.insert(comment.id, at);
            let Some(thread) = threads.get_mut(at.to_usize()) else {
                continue;
            };
            if root == comment.id {
                thread.resolved = match comment.state {
                    CommentState::Open => ThreadState::Open,
                    CommentState::Resolved => ThreadState::Resolved,
                };
            }
            let reply = IrReply {
                author: display_name(&comment.author),
                created_at: self.date(comment.date),
                text: comment
                    .paragraphs
                    .iter()
                    .map(paragraph_text)
                    .collect::<Vec<_>>()
                    .join("\n"),
            };
            // The opening body leads its thread whatever order the file
            // lists the comments in.
            if root == comment.id {
                thread.replies.insert(0, reply);
            } else {
                thread.replies.push(reply);
            }
        }
        threads
    }

    fn blocks(&mut self, blocks: &[Block]) -> Vec<IrBlock> {
        let mut out = Vec::new();
        // The items of the list being read, each with its level.
        let mut items: Vec<(Bounded<ListDepth>, IrBlock)> = Vec::new();
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) if paragraph.list.is_some() => {
                    if let Some(item) = self.list_item(paragraph) {
                        items.push(item);
                    }
                }
                Block::Paragraph(paragraph) => {
                    out.extend(nest(std::mem::take(&mut items)));
                    self.paragraph(paragraph, &mut out);
                }
                Block::Table(table) => {
                    out.extend(nest(std::mem::take(&mut items)));
                    out.push(self.table(table));
                }
            }
        }
        out.extend(nest(items));
        out
    }

    /// The paragraph's own format. A paragraph of no style and no line
    /// spacing of its own takes the document's when Prose does not keep it.
    fn word_lines(&self, paragraph: &Paragraph) -> ambre_docx::model::ParagraphFormat {
        // The alignment is the paragraph's own field in the model; the form
        // carries it with the rest of the format.
        // A field its style gives already is no format of the paragraph's.
        // A file that spells its style out reads as one that leaves it
        // implicit. An alignment no style gives is the start.
        let inherited = paragraph
            .style
            .as_ref()
            .and_then(|style| self.style_formats.get(style.as_str()))
            .copied()
            .unwrap_or_default();
        fn own<T: PartialEq>(field: Option<T>, inherited: Option<T>) -> Option<T> {
            field.filter(|value| Some(value) != inherited.as_ref())
        }
        let own_format = paragraph.format;
        let zero = ambre_core::PrintLength::<ambre_core::Pt>::ZERO;
        let mut format = ambre_docx::model::ParagraphFormat {
            align: own(
                paragraph.align,
                Some(
                    inherited
                        .align
                        .unwrap_or(ambre_docx::model::Alignment::Start),
                ),
            ),
            // An indent no style gives is none: an own indent of zero sets
            // nothing.
            indent_left: own(own_format.indent_left, inherited.indent_left.or(Some(zero))),
            indent_right: own(
                own_format.indent_right,
                inherited.indent_right.or(Some(zero)),
            ),
            indent_first: own(
                own_format.indent_first,
                inherited.indent_first.or(Some(zero)),
            ),
            space_before: own(own_format.space_before, inherited.space_before),
            space_after: own(own_format.space_after, inherited.space_after),
            keep_next: own(own_format.keep_next, inherited.keep_next),
            keep_lines: own(own_format.keep_lines, inherited.keep_lines),
            // Widow control is on where no level of the file sets it.
            widow_control: own(
                own_format.widow_control,
                Some(
                    inherited
                        .widow_control
                        .unwrap_or(ambre_docx::model::WidowControl::On),
                ),
            ),
            line: own(own_format.line, inherited.line),
        };
        // Prose keeps a document line spacing that is a multiple of the
        // line (`PROSE-IO-170`). It keeps an exact or a least height on the
        // paragraph alone.
        if format.line.is_none()
            && paragraph.style.is_none()
            && !matches!(
                self.default_line,
                Some(ambre_docx::model::LineSpacing::Auto(_))
            )
        {
            format.line = self.default_line;
        }
        format
    }

    /// The whole format of a note's paragraph: its own fields over its
    /// style's, over the document's. No named style of the document carries
    /// a note, so the note holds them all, as Word lays a note out
    /// (`PROSE-IO-169`).
    fn note_format(&self, paragraph: &Paragraph) -> ambre_docx::model::ParagraphFormat {
        let style = paragraph
            .style
            .as_ref()
            .and_then(|style| self.style_formats.get(style.as_str()))
            .copied()
            .unwrap_or_default();
        let own = paragraph.format;
        ambre_docx::model::ParagraphFormat {
            align: paragraph.align.or(style.align),
            indent_left: own.indent_left.or(style.indent_left),
            indent_right: own.indent_right.or(style.indent_right),
            indent_first: own.indent_first.or(style.indent_first),
            space_before: own.space_before.or(style.space_before),
            space_after: own.space_after.or(style.space_after),
            keep_next: own.keep_next.or(style.keep_next),
            keep_lines: own.keep_lines.or(style.keep_lines),
            widow_control: own.widow_control.or(style.widow_control),
            line: own.line.or(style.line).or(self.default_line),
        }
    }

    fn list_item(&mut self, paragraph: &Paragraph) -> Option<(Bounded<ListDepth>, IrBlock)> {
        let list = paragraph.list?;
        let style = match list.kind {
            ListKind::Bullet => IrListStyle::Bullet,
            ListKind::Numbered(format) => IrListStyle::Ordered(match format {
                NumberFormat::Decimal => IrOrderedStyle::Decimal,
                NumberFormat::LowerLetter => IrOrderedStyle::LowerAlpha,
                NumberFormat::UpperLetter => IrOrderedStyle::UpperAlpha,
                NumberFormat::LowerRoman => IrOrderedStyle::LowerRoman,
                NumberFormat::UpperRoman => IrOrderedStyle::UpperRoman,
            }),
        };
        let mut images = Vec::new();
        let runs = self.runs(&paragraph.inlines, &mut images);
        // A picture in the item's line rides as its child. The tree takes a
        // picture at the root alone. So the builder lifts it beside the list
        // and reports the lift, rather than dropping it
        // (`PROSE-FEAT-053`).
        Some((
            list.level,
            IrBlock::ListItem {
                style,
                runs,
                children: images,
                format: self.word_lines(paragraph),
                marker: list.marker,
            },
        ))
    }

    /// One paragraph, as one block or more. A page break splits it, and a
    /// picture in its line follows it as a block of its own.
    fn paragraph(&mut self, paragraph: &Paragraph, out: &mut Vec<IrBlock>) {
        let pieces = paragraph
            .inlines
            .split(|inline| matches!(inline, Inline::Break(BreakKind::Page)));
        for (at, piece) in pieces.enumerate() {
            if at > 0 {
                out.push(IrBlock::PageBreak);
            }
            // A page break alone in its paragraph is the whole block.
            if piece.is_empty() && at > 0 {
                continue;
            }
            if piece.is_empty() && paragraph_has_page_break(paragraph) {
                continue;
            }
            let mut images = Vec::new();
            let block = match paragraph.role {
                ParagraphRole::Code => IrBlock::CodeBlock {
                    lang: None,
                    text: code_text(piece),
                },
                ParagraphRole::Heading(depth) => IrBlock::Heading {
                    level: StoredLevel::from_stored(depth.get()),
                    style: paragraph.style.clone(),
                    runs: self.runs(piece, &mut images),
                    // The heading's own format, as a paragraph carries it
                    // (`PROSE-IO-162`).
                    format: self.word_lines(paragraph),
                },
                ParagraphRole::Body | ParagraphRole::Title | ParagraphRole::Quote => {
                    // The form carries the paragraph's own format as values.
                    // A title and a quote stay flagged, as a format with no
                    // named style reads them.
                    let mut runs = self.runs(piece, &mut images);
                    // An empty paragraph carries the look of its mark as one
                    // empty run, which Prose keeps on the block.
                    if runs.iter().all(|run| run.text.is_empty()) && images.is_empty() {
                        runs = vec![self.run(
                            &Run {
                                format: paragraph.mark.clone(),
                                ..Run::plain("")
                            },
                            None,
                        )];
                    }
                    IrBlock::Paragraph {
                        styled: OwnStyle::from_bool(paragraph.role != ParagraphRole::Body),
                        style: paragraph.style.clone(),
                        format: empty_line(paragraph, self.word_lines(paragraph), &runs),
                        runs,
                        tabs: paragraph.tabs.clone(),
                    }
                }
            };
            // A paragraph that held nothing but its pictures is those pictures,
            // so a round trip adds no empty paragraph before each one.
            let bare = matches!(&block, IrBlock::Paragraph { runs, .. }
                if runs.iter().all(|run| run.text.trim().is_empty()));
            if !(bare && !images.is_empty()) {
                out.push(block);
            }
            // A picture alone in a centred paragraph is a centred picture.
            // Any other starts where the paragraph's first line starts.
            let start = paragraph.format.indent_left.map_or(0.0, |left| left.get())
                + paragraph
                    .format
                    .indent_first
                    .map_or(0.0, |first| first.get());
            // Word draws the line of a picture at its height plus what the
            // line spacing adds to one line of the paragraph's text. The room
            // stands above the picture (`PROSE-IO-163`).
            let single = ambre_docx::bands::single_line(self.document, paragraph).get();
            let line = paragraph
                .format
                .line
                .or_else(|| {
                    paragraph
                        .style
                        .as_ref()
                        .and_then(|style| self.style_formats.get(style.as_str()))
                        .and_then(|format| format.line)
                })
                .or(self.default_line);
            for image in &mut images {
                if let IrBlock::Image(image) = image {
                    let height = image.height.get();
                    let room = match line {
                        Some(ambre_docx::model::LineSpacing::Auto(share)) => {
                            single * (share.get() / 12.0 - 1.0)
                        }
                        Some(ambre_docx::model::LineSpacing::AtLeast(floor)) => {
                            floor.get() - height
                        }
                        Some(ambre_docx::model::LineSpacing::Exact(_)) | None => 0.0,
                    };
                    // The paragraph's own space before stands there too, and
                    // the sum keeps to the twip a file can write back.
                    let before = paragraph
                        .format
                        .space_before
                        .map_or(0.0, |space| space.get());
                    let room = ((room.max(0.0) + before.max(0.0)) * 20.0).round() / 20.0;
                    image.room = ambre_core::PrintLength::<ambre_core::Pt>::new(room);
                    if paragraph.align == Some(Alignment::Center) {
                        image.align = IrImageAlign::Center;
                    } else {
                        image.indent =
                            ambre_core::PrintLength::<ambre_core::Pt>::new(start.max(0.0));
                    }
                }
            }
            out.extend(images);
        }
    }

    fn table(&mut self, table: &Table) -> IrBlock {
        let merged = table.rows.iter().flat_map(|row| &row.cells).any(|cell| {
            cell.span.get() > 1 || cell.merge != ambre_docx::model::VerticalMerge::None
        });
        IrBlock::Table {
            merged: Merging::from_bool(merged),
            rows: table
                .rows
                .iter()
                .map(|row| IrTableRow {
                    min_height: row.min_height,
                    cant_split: row.cant_split,
                    cells: row
                        .cells
                        .iter()
                        .map(|cell| IrTableCell {
                            styled: OwnStyle::from_bool(cell.fill.is_some()),
                            border: cell.border,
                            blocks: self.blocks(&cell.blocks),
                        })
                        .collect(),
                })
                .collect(),
            columns: self.columns(table),
            rules: table.rules,
        }
    }

    /// The width of each column of `table`. The widths scale down as a whole
    /// when the grid is wider than the text, as Word fits a table to its page. A
    /// grid with no width, or one that does not cover every cell, gives
    /// none.
    fn columns(&self, table: &Table) -> Vec<ambre_core::PrintLength<ambre_core::Pt>> {
        let cols = table
            .rows
            .iter()
            .map(|row| {
                row.cells
                    .iter()
                    .map(|cell| cell.span.get() as usize)
                    .sum::<usize>()
            })
            .max()
            .unwrap_or(0);
        let usable = table.columns.len() == cols
            && table
                .columns
                .iter()
                .all(|width| width.is_finite() && *width > ambre_core::PrintLength::ZERO);
        if !usable {
            return Vec::new();
        }
        let total: f32 = table.columns.iter().map(|width| width.get()).sum();
        let scale = self
            .text_width
            .map_or(1.0, |room| (room.get() / total).min(1.0));
        table.columns.iter().map(|width| *width * scale).collect()
    }

    /// The runs of `inlines`. A picture in the line is moved to `images`.
    fn runs(&mut self, inlines: &[Inline], images: &mut Vec<IrBlock>) -> Vec<IrRun> {
        let mut out: Vec<IrRun> = Vec::new();
        for inline in inlines {
            match inline {
                Inline::Run(run) => out.push(self.run(run, None)),
                // A page field in the text keeps the value it showed: the
                // body has no field (`PROSE-IO-165`).
                Inline::Field(field) => out.push(self.run(
                    &Run {
                        text: field.shown.clone(),
                        format: field.format.clone(),
                        ..Run::default()
                    },
                    None,
                )),
                Inline::Link(link) => {
                    let url = match &link.target {
                        LinkTarget::External(url) => Some(url.clone()),
                        LinkTarget::Anchor(_) => {
                            self.warnings
                                .unsupported(UnsupportedFeature::CrossReference);
                            None
                        }
                    };
                    for run in &link.runs {
                        out.push(self.run(run, url.clone()));
                    }
                }
                Inline::Tab => out.push(self.plain("\t")),
                Inline::Break(_) => out.push(self.plain("\n")),
                Inline::NoteCall(kind, id) => {
                    let Some(note) = self.notes.get(&(note_key(*kind), *id)).copied() else {
                        continue;
                    };
                    if note.kind == NoteKind::Endnote {
                        self.warnings.approximated(UnsupportedFeature::Endnote);
                    }
                    // The call follows the text it ends, as the form keeps it.
                    match out.last_mut().filter(|run| run.footnote_ref.is_none()) {
                        Some(run) => run.footnote_ref = Some(note.ordinal),
                        None => {
                            let mut run = self.plain("");
                            run.footnote_ref = Some(note.ordinal);
                            out.push(run);
                        }
                    }
                }
                Inline::CommentStart(id) => {
                    if let Some(at) = self.threads.get(id).copied()
                        && !self.open.contains(&at)
                    {
                        if Count::<OpenThreads>::of(self.open.len()) < MAX_OPEN_THREADS {
                            self.open.push(at);
                        } else {
                            self.warnings.approximated(UnsupportedFeature::Comment);
                        }
                    }
                }
                Inline::CommentEnd(id) => {
                    if let Some(at) = self.threads.get(id).copied() {
                        self.open.retain(|open| *open != at);
                    }
                }
                Inline::Image(image) => images.push(IrBlock::Image(Box::new(IrImage {
                    alt: image.description.clone(),
                    width: image.width,
                    height: image.height,
                    bytes: Some(IrImageBytes {
                        format: image.format,
                        data: image.bytes.clone(),
                    }),
                    ..IrImage::default()
                }))),
            }
        }
        out
    }

    /// The instant of a Word date: its UTC instant when the file gives one,
    /// else its wall time read in the session's zone, reported.
    fn date(&mut self, date: Option<WordDate>) -> Option<Instant<Authored>> {
        match date? {
            WordDate::Zoned { utc, .. } => Some(utc),
            WordDate::Floating(wall) => {
                self.warnings.record(
                    FormConstruct::Word(WordConstruct::LocalDate),
                    FormOutcome::Approximated,
                    crate::report::ONE,
                );
                self.zone.instant_of(wall)
            }
        }
    }

    /// A run of text under the threads open here, with no format.
    fn plain(&self, text: &str) -> IrRun {
        IrRun {
            comments: self.open.clone(),
            ..IrRun::plain(text)
        }
    }

    fn run(&mut self, run: &Run, link: Option<ambre_core::LinkUrl>) -> IrRun {
        let format = &run.format;
        let mut out = IrRun {
            bold: format.bold,
            italic: if format.italic == Slant::Italic {
                Slant::Italic
            } else {
                Slant::Upright
            },
            underline: if format.underline == Underline::Underlined {
                Underline::Underlined
            } else {
                Underline::Plain
            },
            strikethrough: if format.strike == Strikethrough::Struck {
                Strikethrough::Struck
            } else {
                Strikethrough::Plain
            },
            casing: format.casing,
            superscript: if format.position == VerticalPosition::Superscript {
                Superscript::Raised
            } else {
                Superscript::Level
            },
            subscript: if format.position == VerticalPosition::Subscript {
                Subscript::Lowered
            } else {
                Subscript::Level
            },
            link,
            style: run.style.clone(),
            // The form carries each of the four as a value, so a Word run
            // never sets `styled` (`PROSE-IO-149`).
            look: IrLook {
                color: format.color.map(|rgb| rgb.to_rgba(Alpha::OPAQUE)),
                background: format.fill.map(|rgb| rgb.to_rgba(Alpha::OPAQUE)),
                font_size: format.size,
                font_family: format.font.as_deref().map(FontFamily::from_label),
            },
            ..self.plain(&run.text)
        };
        if let Some(revision) = &run.revision {
            let next = Pos::<IrChange>::from_usize(self.ir_suggestions.len());
            let at = *self.suggestions.entry(revision.id).or_insert(next);
            if at == next {
                let date = self.date(revision.date);
                self.ir_suggestions.push(IrSuggestion {
                    kind: match revision.kind {
                        RevisionKind::Insertion => SuggestionKind::Insertion,
                        RevisionKind::Deletion => SuggestionKind::Deletion,
                    },
                    author: display_name(&revision.author),
                    date,
                });
            }
            match revision.kind {
                RevisionKind::Insertion => out.insertion = Some(at),
                RevisionKind::Deletion => out.deletion = Some(at),
            }
        }
        out
    }

    /// The footnote bodies, the endnotes after them, each flattened into
    /// one run of paragraphs, in the format of the first.
    fn footnotes(&mut self, document: &WordDocument) -> Vec<IrFootnote> {
        let notes = document
            .footnotes
            .iter()
            .map(|note| (NoteKind::Footnote, note))
            .chain(
                document
                    .endnotes
                    .iter()
                    .map(|note| (NoteKind::Endnote, note)),
            );
        let mut out = Vec::new();
        for (kind, note) in notes {
            let Some(reference) = self.notes.get(&(note_key(kind), note.id)).copied() else {
                continue;
            };
            let mut images = Vec::new();
            let mut runs = Vec::new();
            let mut format: Option<ambre_docx::model::ParagraphFormat> = None;
            // The lines the empty paragraphs after the text stand, in points.
            let mut below = 0.0_f32;
            for block in &note.blocks {
                let Block::Paragraph(paragraph) = block else {
                    continue;
                };
                let text = self.runs(&paragraph.inlines, &mut images);
                if format.is_none() {
                    format = Some(self.note_format(paragraph));
                    runs.extend(text);
                    continue;
                }
                // A text holds no line break, so a later paragraph follows
                // the text after a space. An empty one stands below it as
                // the line Word draws (`PROSE-IO-169`).
                if text.iter().all(|run| run.text.is_empty()) {
                    let share = match self.note_format(paragraph).line {
                        Some(ambre_docx::model::LineSpacing::Auto(share)) => share.get() / 12.0,
                        _ => 1.0,
                    };
                    below += ambre_docx::bands::single_line(document, paragraph).get() * share;
                } else {
                    below = 0.0;
                    runs.push(self.plain(" "));
                    runs.extend(text);
                }
            }
            let mut format = format.unwrap_or_default();
            if below > 0.0 {
                let after = format.space_after.map_or(0.0, |after| after.get());
                format.space_after = Some(ambre_core::PrintLength::new(after + below));
            }
            out.push(IrFootnote {
                ordinal: reference.ordinal,
                runs,
                format,
            });
        }
        out
    }
}

/// The items of one list, each nested under the last item of a lower level
/// before it. The levels are 0 to 8, so the nesting is nine deep at most.
fn nest(items: Vec<(Bounded<ListDepth>, IrBlock)>) -> Vec<IrBlock> {
    let mut out = Vec::new();
    let mut rest = items.into_iter().peekable();
    while let Some((level, mut item)) = rest.next() {
        let mut deeper = Vec::new();
        while let Some((next, _)) = rest.peek() {
            if *next <= level {
                break;
            }
            if let Some(child) = rest.next() {
                deeper.push(child);
            }
        }
        if let IrBlock::ListItem { children, .. } = &mut item {
            *children = nest(deeper);
        }
        out.push(item);
    }
    out
}

/// The height of a single Word line over the size of its font: the face's
/// ascent and descent over its em. A family no metric face stands in for
/// takes the common figure.
fn word_leading(face: Option<&str>) -> f32 {
    face.and_then(ambre_core::MetricFace::for_label)
        .map_or(1.17, ambre_core::MetricFace::line_factor)
}

/// The format of a paragraph, with the floor Word gives the line of an empty
/// one. The floor is the size of its mark times its line, as
/// [`Reader::word_lines`] gave it. Prose sizes an empty line by the document defaults alone.
fn empty_line(
    paragraph: &Paragraph,
    mut format: ambre_docx::model::ParagraphFormat,
    runs: &[IrRun],
) -> ambre_docx::model::ParagraphFormat {
    use ambre_docx::model::LineSpacing;
    let empty = runs.iter().all(|run| run.text.is_empty());
    let share = match format.line {
        None => Some(word_leading(paragraph.mark.font.as_deref())),
        Some(LineSpacing::Auto(share)) => {
            Some(share.get() / 12.0 * word_leading(paragraph.mark.font.as_deref()))
        }
        Some(LineSpacing::Exact(_) | LineSpacing::AtLeast(_)) => None,
    };
    if empty
        && let Some(size) = paragraph.mark.size
        && let Some(share) = share
    {
        format.line = Some(LineSpacing::AtLeast(ambre_core::PrintLength::<
            ambre_core::Pt,
        >::new(size.points() * share)));
    }
    format
}

fn paragraph_has_page_break(paragraph: &Paragraph) -> bool {
    paragraph
        .inlines
        .iter()
        .any(|inline| matches!(inline, Inline::Break(BreakKind::Page)))
}

/// The text of a code paragraph: each line break a line feed.
fn code_text(inlines: &[Inline]) -> String {
    let mut text = String::new();
    for inline in inlines {
        match inline {
            Inline::Run(run) => text.push_str(&run.text),
            Inline::Link(link) => link.runs.iter().for_each(|run| text.push_str(&run.text)),
            Inline::Break(_) => text.push('\n'),
            Inline::Tab => text.push('\t'),
            _ => {}
        }
    }
    text
}

/// The text of one comment paragraph.
fn paragraph_text(paragraph: &Paragraph) -> String {
    code_text(&paragraph.inlines)
}

/// The name a Word annotation gives, as a display name. An empty name, or
/// one past the rule, is no name.
fn display_name(author: &str) -> Option<Validated<ambre_core::DisplayName>> {
    Validated::<ambre_core::DisplayName>::parse(author).ok()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "word_read_tests.rs"]
mod tests;

/// The line of a header or a footer: the first paragraph of the band that
/// shows anything, its text and its page fields (`PROSE-IO-165`). A band
/// holds one line, so a second line, a table or a picture is named
/// approximated.
fn band(blocks: &[Block], warnings: &mut FormReport) -> IrBand {
    let shows = |paragraph: &&Paragraph| {
        paragraph.inlines.iter().any(|inline| match inline {
            Inline::Run(run) => !run.text.trim().is_empty(),
            Inline::Field(_) | Inline::Image(_) => true,
            Inline::Link(link) => link.runs.iter().any(|run| !run.text.trim().is_empty()),
            _ => false,
        })
    };
    let mut lines = blocks.iter().filter_map(|block| match block {
        Block::Paragraph(paragraph) => Some(paragraph),
        _ => None,
    });
    let first = lines.by_ref().find(shows);
    let mut lost = lines.any(|paragraph| shows(&paragraph))
        || blocks
            .iter()
            .any(|block| !matches!(block, Block::Paragraph(_)));
    let mut parts: Vec<IrBandPart> = Vec::new();
    let push_text = |parts: &mut Vec<IrBandPart>, text: &str| match parts.last_mut() {
        Some(IrBandPart::Text(held)) => held.push_str(text),
        _ => parts.push(IrBandPart::Text(text.to_owned())),
    };
    for inline in first.map_or(&[][..], |paragraph| &paragraph.inlines) {
        match inline {
            Inline::Run(run) => push_text(&mut parts, &run.text),
            Inline::Link(link) => {
                for run in &link.runs {
                    push_text(&mut parts, &run.text);
                }
            }
            Inline::Tab => push_text(&mut parts, "\t"),
            Inline::Field(field) => parts.push(IrBandPart::Field(field.kind)),
            Inline::Image(_) => lost = true,
            _ => {}
        }
    }
    if lost {
        warnings.approximated(UnsupportedFeature::HeaderAndFooter);
    }
    // The space at either end of the line shows nothing.
    if let Some(IrBandPart::Text(text)) = parts.last_mut() {
        text.truncate(text.trim_end().len());
    }
    if let Some(IrBandPart::Text(text)) = parts.first_mut() {
        *text = text.trim_start().to_owned();
    }
    parts.retain(|part| !matches!(part, IrBandPart::Text(text) if text.is_empty()));
    IrBand {
        align: first.and_then(|paragraph| paragraph.align),
        parts,
        height: ambre_core::PrintLength::ZERO,
    }
}
