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

use std::collections::{BTreeMap, BTreeSet};

use ambre_core::Bounded;
use ambre_core::index::Pos;
use ambre_core::{Alpha, Authored, FontFamily, Instant, Ordinal, ThreadState, Validated};
use ambre_docx::WordConstruct;
use ambre_docx::model::WordDate;
use ambre_docx::model::{
    Alignment, Block, BreakKind, CommentMarker, CommentState, Inline, LinkTarget, ListDepth,
    ListKind, NoteKind, NoteMarker, NumberFormat, Paragraph, ParagraphRole, RevisionKind,
    RevisionMarker, Run, VerticalPosition, WordId,
};
use ambre_docx::{WordDocument, WordReport};

use crate::word_band::band;
use crate::word_format::{empty_line, style_formats};
use crate::word_section::read_bands;
use crate::zone::Zone;
use crate::{
    Banding, FootnoteCall, FormConstruct, FormOutcome, FormReport, IrBand, IrBlock, IrChange,
    IrComment, IrFootnote, IrImage, IrImageAlign, IrImageBytes, IrImageWrap, IrListStyle, IrLook,
    IrMeta, IrOrderedStyle, IrReply, IrRun, IrSection, IrStyles, IrSuggestion, IrThread, OwnStyle,
    Paging, ProseIr, StoredLevel, Subscript, SuggestionKind, Superscript, TodoMark,
    UnsupportedFeature,
};
use ambre_core::Flag as _;
use ambre_core::{Count, NarrowCount, PrintLength, Pt};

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
    warnings.absorb(report);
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
        text_width: text_width(document.page),
    };
    reader.number_notes(document);
    let comments = reader.threads(document);
    let mut blocks = reader.blocks(&document.body);
    let footnotes = reader.footnotes(document);
    let first = (
        reader.band(document.header.as_deref()),
        reader.band(document.footer.as_deref()),
    );
    // Each later section, its break ahead of its text (`PROSE-IO-215`).
    let mut drawn = first.clone();
    for section in &document.sections {
        let bands = (
            reader.band(section.header.as_deref()),
            reader.band(section.footer.as_deref()),
        );
        blocks.push(IrBlock::SectionBreak(Box::new(IrSection {
            page: section.page,
            bands: read_bands(bands, &mut drawn),
            numbers: section.numbers,
        })));
        reader.text_width = text_width(section.page);
        blocks.extend(reader.blocks(&section.body));
    }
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
            header: first.0,
            footer: first.1,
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

/// The width between the margins of `page`, `None` for a page with none.
fn text_width(page: Option<ambre_docx::model::PageSetup>) -> Option<PrintLength<Pt>> {
    page.map(|page| page.text_width())
        .filter(|width| width.is_finite() && *width > PrintLength::ZERO)
}

/// The note a call names: its ordinal, and whether Word calls it an endnote.
#[derive(Clone, Copy)]
struct NoteRef {
    ordinal: Ordinal<FootnoteCall>,
    kind: NoteKind,
}

/// The walk of one document into the form, and what it has met so far.
pub(super) struct Reader<'a> {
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
    pub(super) default_line: Option<ambre_docx::model::LineSpacing>,
    /// The format each paragraph style gives, each field its own or its
    /// nearest parent's.
    pub(super) style_formats: BTreeMap<String, ambre_docx::model::ParagraphFormat>,
    /// The width between the margins of the page, which a table wider than
    /// it is fitted to.
    pub(super) text_width: Option<PrintLength<Pt>>,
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
    /// The line of a header or a footer the file gives.
    fn band(&mut self, blocks: Option<&[Block]>) -> Option<IrBand> {
        blocks.map(|blocks| band(blocks, &mut self.warnings))
    }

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

    pub(super) fn blocks(&mut self, blocks: &[Block]) -> Vec<IrBlock> {
        let blocks = crate::word_drop_cap::joined(blocks);
        let mut out = Vec::new();
        // The items of the list being read, each with its level.
        let mut items: Vec<(Bounded<ListDepth>, IrBlock)> = Vec::new();
        for block in blocks.iter() {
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

    fn list_item(&mut self, paragraph: &Paragraph) -> Option<(Bounded<ListDepth>, IrBlock)> {
        let list = paragraph.list?;
        // A bullet that is a box reads as a to-do item (`PROSE-IO-211`).
        let ticked = (list.kind == ListKind::Bullet)
            .then(|| list.marker?.before.and_then(TodoMark::of_glyph))
            .flatten();
        let style = match list.kind {
            ListKind::Bullet => ticked.map_or(IrListStyle::Bullet, IrListStyle::Todo),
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
        if images.iter().any(floats) {
            self.warnings.approximated(UnsupportedFeature::TextBeside);
        }
        Some((
            list.level,
            IrBlock::ListItem {
                style,
                runs,
                children: images,
                format: self.word_lines(paragraph),
                marker: list.marker.filter(|_| ticked.is_none()),
                // The item keeps the style its paragraph names
                // (`PROSE-STYLE-082`).
                paragraph_style: paragraph.style.clone(),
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
                        // The letter opens the first piece alone.
                        drop_cap: paragraph.drop_cap.clone().filter(|_| at == 0),
                    }
                }
            };
            // A paragraph that held nothing but its pictures is those pictures,
            // so a round trip adds no empty paragraph before each one.
            let bare = matches!(&block, IrBlock::Paragraph { runs, .. }
                if runs.iter().all(|run| run.text.trim().is_empty()));
            let block = (!bare || images.is_empty()).then_some(block);
            // A picture takes the alignment of its paragraph, which the
            // paragraph or its style names (`PROSE-IO-187`). At the left, it
            // starts where the paragraph's first line starts.
            let named = paragraph
                .style
                .as_ref()
                .and_then(|style| self.style_formats.get(style.as_str()));
            let align = image_align(paragraph.align.or_else(|| named?.align));
            // A floating picture that names its own side stands there
            // instead (`PROSE-IO-190`). `runs` kept the order of the file.
            let places = piece.iter().filter_map(|inline| match inline {
                Inline::Image(image) => Some(image.place),
                _ => None,
            });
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
                .or_else(|| named?.line)
                .or(self.default_line);
            for (image, place) in images.iter_mut().zip(places) {
                if let IrBlock::Image(image) = image {
                    let height = image.height.get();
                    let room = match line {
                        // Its paragraph draws no line for it.
                        _ if image.wrap != IrImageWrap::Alone => 0.0,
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
                    if place.is_none() {
                        image.align = align;
                    }
                    if place.is_none() && align == IrImageAlign::Block {
                        image.indent =
                            ambre_core::PrintLength::<ambre_core::Pt>::new(start.max(0.0));
                    }
                }
            }
            // The text of the paragraph stands beside a picture that floats in
            // it, so that picture comes first (`PROSE-IO-201`).
            let (beside, after): (Vec<_>, Vec<_>) = images.into_iter().partition(floats);
            out.extend(beside);
            out.extend(block);
            out.extend(after);
        }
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
                    align: image_align(image.place),
                    wrap: image.beside.map_or(IrImageWrap::Alone, |beside| {
                        IrImageWrap::Beside(beside.distance)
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
            italic: format.italic,
            underline: format.underline,
            strikethrough: format.strike,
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

/// Whether `block` is a picture with text beside it.
fn floats(block: &IrBlock) -> bool {
    matches!(block, IrBlock::Image(image) if image.wrap != IrImageWrap::Alone)
}

/// Where a picture stands whose paragraph, or whose own frame, names `side`.
const fn image_align(side: Option<Alignment>) -> IrImageAlign {
    match side {
        Some(Alignment::Center) => IrImageAlign::Center,
        Some(Alignment::End) => IrImageAlign::Right,
        Some(Alignment::Start | Alignment::Justified) | None => IrImageAlign::Block,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "word_read_tests.rs"]
mod tests;
