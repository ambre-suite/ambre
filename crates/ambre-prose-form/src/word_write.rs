//! The Word writer's half of the mapping: Prose's intermediate form into the
//! Word model (`4-Prose/features/ambre-spec-prose-import-export.md section
//! 3`). It runs in the Office converter module.
//!
//! The Office converter module turns the model into a package
//! (`ambre_docx::write`). This half sees no document and no package: it maps
//! one form onto one model, and reports each construct the model holds no
//! form for. A construct it writes as the nearest thing Word holds is
//! approximated (`PROSE-IO-006`), and one it cannot write at all is dropped
//! (`PROSE-IO-004`).
//!
//! A comment thread becomes a Word comment and one reply per later body. A
//! suggestion becomes a tracked change on each run it covers
//! (`PROSE-IO-060`).

use ambre_core::index::Pos;
use ambre_core::{Bounded, Count, PrintLength, Pt, Slant, Strikethrough, ThreadState, Underline};
use ambre_docx::WordDocument;
use ambre_docx::floating::{Beside, Side};
use ambre_docx::model::{
    Alignment, Block, BreakKind, Comment, CommentMarker, CommentState, HeadingDepth, Image, Inline,
    Link, LinkTarget, ListDepth, ListInstance, ListKind, ListMembership, Margins, Note, NoteKind,
    NumberFormat, Orientation, PageSetup, Paragraph, ParagraphRole, Revision, RevisionKind, Run,
    RunFormat, Table, TableCell, TableRow, VerticalPosition, WordDate, WordId,
};

use crate::zone::Zone;
use crate::{
    Banding, FormReport, InlineCode, IrBlock, IrChange, IrImage, IrImageAlign, IrImageWrap,
    IrListStyle, IrOrderedStyle, IrRun, IrThread, OwnStyle, Paging, ProseIr, Subscript,
    SuggestionKind, Superscript, UnsupportedFeature,
};
use ambre_core::Flag as _;

/// The monospace family a run of inline code takes in Word, which has no
/// such run. Word ships it on every platform it runs on.
const CODE_FONT: &str = "Courier New";

/// The page a paged document takes in Word when the form carries none: A4
/// portrait, 25.4 mm margins, which the writer reports approximated.
const A4: PageSetup = PageSetup {
    width: PrintLength::<Pt>::new(595.3),
    height: PrintLength::<Pt>::new(841.9),
    margins: Margins {
        top: PrintLength::<Pt>::new(72.0),
        bottom: PrintLength::<Pt>::new(72.0),
        left: PrintLength::<Pt>::new(72.0),
        right: PrintLength::<Pt>::new(72.0),
    },
    orientation: Orientation::Portrait,
};

/// How deep a list item nests, its outermost item at zero.
pub enum ItemDepth {}

impl ambre_core::NarrowCount for ItemDepth {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ItemDepth");
}

/// The Word model of `ir`, and the report of what Word could not hold.
#[must_use]
///
/// Each date is written as its wall time in `zone`, the session's zone, with
/// its UTC instant beside it (`PROSE-IO-085`).
pub fn write(ir: &ProseIr, zone: &Zone) -> (WordDocument, FormReport) {
    let mut writer = Writer {
        zone,
        ir,
        warnings: FormReport::default(),
        next_list: WordId::new(1),
    };
    let mut document = WordDocument {
        title: ir.meta.title.clone(),
        // The styles a file brought in leave with it, so a paragraph and a
        // run name the style they named (`PROSE-IO-133`).
        styles: ir.styles.named.clone(),
        default_run: ir.styles.default_run.clone(),
        default_paragraph: ir.styles.default_paragraph,
        ..WordDocument::default()
    };
    // The page the form carries leaves as itself (`PROSE-IO-155`).
    if let Some(page) = ir.meta.page {
        document.page = Some(page);
    } else if ir.meta.paged == Paging::Paged {
        document.page = Some(A4);
        writer.warnings.approximated(UnsupportedFeature::PageFormat);
    }
    // A band whose line the form carries leaves as itself (`PROSE-IO-165`).
    document.header = ir.meta.header.as_ref().map(band);
    document.footer = ir.meta.footer.as_ref().map(band);
    // A Prose band stands inside the margins and a Word band in them: the
    // margin takes the height of the line back (`PROSE-IO-166`).
    let heights = (
        ir.meta.header.as_ref().map(|band| band.height),
        ir.meta.footer.as_ref().map(|band| band.height),
    );
    if let Some(page) = &mut document.page {
        if let Some(height) = heights.0 {
            page.margins.top = PrintLength::new(page.margins.top.get() + height.get());
        }
        if let Some(height) = heights.1 {
            page.margins.bottom = PrintLength::new(page.margins.bottom.get() + height.get());
        }
    }
    if ir.meta.bands == Banding::Banded && ir.meta.header.is_none() && ir.meta.footer.is_none() {
        writer
            .warnings
            .unsupported(UnsupportedFeature::HeaderAndFooter);
    }
    document.body = writer.blocks(&ir.blocks);
    document.footnotes = ir
        .footnotes
        .iter()
        .map(|note| Note {
            id: WordId::new(note.ordinal.get()),
            blocks: vec![Block::Paragraph(Paragraph {
                inlines: writer.inlines(&note.runs),
                ..Paragraph::default()
            })],
        })
        .collect();
    document.comments = writer.comments();
    (document, writer.warnings)
}

/// A single line, as Word counts it: twelve points to the line.
const SINGLE_LINE: ambre_docx::model::LineSpacing =
    ambre_docx::model::LineSpacing::Auto(PrintLength::new(12.0));

struct Writer<'a> {
    zone: &'a Zone,
    ir: &'a ProseIr,
    warnings: FormReport,
    /// The id the next list takes. A list runs over consecutive items, and
    /// the next run of items starts its count again.
    next_list: WordId<ListInstance>,
}

/// One level of a list, and the kind its paragraphs show.
#[derive(Clone, Copy)]
struct LevelKind {
    level: Bounded<ListDepth>,
    kind: ListKind,
}

/// The level and kind of each paragraph of `blocks` in the list `list`.
fn level_kinds(blocks: &[Block], list: WordId<ListInstance>) -> Vec<LevelKind> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(Paragraph {
                list: Some(member), ..
            }) if member.list == list => Some(LevelKind {
                level: member.level,
                kind: member.kind,
            }),
            _ => None,
        })
        .collect()
}

/// Move each paragraph of `blocks` in the list `from` to the list `to`.
fn relist(blocks: &mut [Block], from: WordId<ListInstance>, to: WordId<ListInstance>) {
    for block in blocks {
        if let Block::Paragraph(Paragraph {
            list: Some(member), ..
        }) = block
            && member.list == from
        {
            member.list = to;
        }
    }
}

/// The Word comment id of a thread: its place in the form.
fn thread_id(at: Pos<IrThread>) -> WordId<CommentMarker> {
    WordId::new(at.get())
}

impl Writer<'_> {
    /// The date Word reads: the wall time in the session's zone, and the
    /// UTC instant beside it.
    fn word_date(&self, utc: ambre_core::Instant<ambre_core::Authored>) -> WordDate {
        WordDate::Zoned {
            utc,
            // A date past the range a clock spells keeps its instant.
            wall: self.zone.wall_of(utc).unwrap_or(utc),
        }
    }

    /// The id of a new list: the next one, and the count moves on.
    fn mint_list(&mut self) -> WordId<ListInstance> {
        let id = self.next_list;
        self.next_list = WordId::new(id.get().saturating_add(1));
        id
    }

    /// The blocks of one container. Consecutive items share one list while
    /// each level keeps one kind. An item whose subtree gives a level
    /// another kind starts a new list. Word holds one kind per level of a
    /// list, so a shared list would read back with the first kind.
    fn blocks(&mut self, blocks: &[IrBlock]) -> Vec<Block> {
        let mut out = Vec::new();
        let mut list: Option<(WordId<ListInstance>, Vec<LevelKind>)> = None;
        // The picture the next paragraph runs beside.
        let mut floating: Option<Image> = None;
        for (at, block) in blocks.iter().enumerate() {
            if let IrBlock::Image(image) = block
                && let Some(image) = beside_next(image, blocks.get(at + 1))
            {
                list = None;
                floating = Some(image);
                continue;
            }
            let first = out.len();
            if let IrBlock::ListItem { .. } = block {
                let start = out.len();
                let (mut id, mut kinds) = match list.take() {
                    Some(open) => open,
                    None => (self.mint_list(), Vec::new()),
                };
                self.list_item(block, id, Count::ZERO, &mut out);
                let fresh = level_kinds(out.get(start..).unwrap_or_default(), id);
                let clash = fresh.iter().any(|new| {
                    kinds
                        .iter()
                        .any(|old| old.level == new.level && old.kind != new.kind)
                });
                if clash {
                    let moved = self.mint_list();
                    relist(out.get_mut(start..).unwrap_or_default(), id, moved);
                    id = moved;
                    kinds.clear();
                }
                kinds.extend(fresh);
                list = Some((id, kinds));
            } else {
                list = None;
                self.block(block, &mut out);
            }
            if let Some(image) = floating.take()
                && let Some(Block::Paragraph(paragraph)) = out.get_mut(first)
            {
                paragraph.inlines.insert(0, Inline::Image(image));
            }
        }
        out
    }

    /// One item and the items nested in it, each a paragraph of the list one
    /// level deeper. A block other than an item follows the item, outside
    /// the list: Word nests no block in a paragraph.
    fn list_item(
        &mut self,
        block: &IrBlock,
        list: WordId<ListInstance>,
        depth: Count<ItemDepth>,
        out: &mut Vec<Block>,
    ) {
        let IrBlock::ListItem {
            style,
            runs,
            children,
            format: _,
            marker,
            paragraph_style,
        } = block
        else {
            self.warnings
                .approximated(UnsupportedFeature::BlockInListItem);
            self.block(block, out);
            return;
        };
        let level = Bounded::<ListDepth>::saturating_from(i64::from(depth.get()));
        if u32::from(level.get()) < depth.get() {
            self.warnings.approximated(UnsupportedFeature::ListDepth);
        }
        let kind = match style {
            IrListStyle::Bullet => ListKind::Bullet,
            IrListStyle::Todo(_) => {
                self.warnings.approximated(UnsupportedFeature::TodoItem);
                ListKind::Bullet
            }
            IrListStyle::Ordered(ordered) => ListKind::Numbered(match ordered {
                IrOrderedStyle::Decimal => NumberFormat::Decimal,
                IrOrderedStyle::LowerAlpha => NumberFormat::LowerLetter,
                IrOrderedStyle::UpperAlpha => NumberFormat::UpperLetter,
                IrOrderedStyle::LowerRoman => NumberFormat::LowerRoman,
                IrOrderedStyle::UpperRoman => NumberFormat::UpperRoman,
            }),
        };
        out.push(Block::Paragraph(Paragraph {
            list: Some(ListMembership {
                list,
                level,
                kind,
                marker: *marker,
            }),
            inlines: self.inlines(runs),
            // The numbered paragraph names the item's style: `w:pStyle` in
            // Word, `text:style-name` in OpenDocument (`PROSE-STYLE-082`).
            style: paragraph_style.clone(),
            ..Paragraph::default()
        }));
        for child in children {
            self.list_item(child, list, depth.incremented(), out);
        }
    }

    /// A picture, as a paragraph of its own holding it, aligned as the
    /// picture is (`PROSE-IO-108`). A picture whose bytes the export could not get is a
    /// paragraph holding its alternative text in brackets, and a line of the
    /// report (`PROSE-IO-008`). The caption is the paragraph under it.
    fn image(&mut self, image: &IrImage, out: &mut Vec<Block>) {
        if image.wrap != IrImageWrap::Alone {
            self.warnings.approximated(UnsupportedFeature::TextBeside);
        }
        let align = match image.align {
            IrImageAlign::Center => Some(Alignment::Center),
            IrImageAlign::Right => Some(Alignment::End),
            IrImageAlign::Block | IrImageAlign::Left => None,
        };
        let inline = match &image.bytes {
            Some(bytes) => Inline::Image(Image {
                description: image.alt.clone(),
                width: image.width,
                height: image.height,
                format: bytes.format,
                bytes: bytes.data.clone(),
                place: None,
                beside: None,
            }),
            None => {
                self.warnings
                    .approximated(UnsupportedFeature::PictureMissing);
                Inline::Run(Run::plain(format!("[{}]", image.alt)))
            }
        };
        // A picture set in from the margin is the indent of its paragraph.
        let format = ambre_docx::model::ParagraphFormat {
            indent_left: (image.indent.get() > 0.0 && align.is_none()).then_some(image.indent),
            // The room above the picture is the space before its paragraph
            // (`PROSE-IO-163`).
            space_before: (image.room.get() > 0.0).then_some(image.room),
            // The room is all Prose sets above the picture. A line spacing
            // the document gives every paragraph would add to it, so the
            // picture's paragraph spaces its line single.
            line: self
                .ir
                .styles
                .default_paragraph
                .line
                .filter(|line| *line != SINGLE_LINE)
                .map(|_| SINGLE_LINE),
            ..ambre_docx::model::ParagraphFormat::default()
        };
        out.push(Block::Paragraph(Paragraph {
            align,
            format,
            inlines: vec![inline],
            ..Paragraph::default()
        }));
        if !image.caption.as_str().is_empty() {
            self.warnings
                .approximated(UnsupportedFeature::PictureCaption);
            out.push(Block::Paragraph(Paragraph {
                align,
                inlines: vec![Inline::Run(Run::plain(image.caption.as_str()))],
                ..Paragraph::default()
            }));
        }
    }

    fn block(&mut self, block: &IrBlock, out: &mut Vec<Block>) {
        match block {
            IrBlock::Paragraph {
                styled,
                style,
                runs,
                tabs,
                format,
                drop_cap,
            } => {
                if *styled == OwnStyle::Styled {
                    self.warnings
                        .unsupported(UnsupportedFeature::ParagraphFormatting);
                }
                out.push(Block::Paragraph(Paragraph {
                    style: style.clone(),
                    inlines: self.inlines(runs),
                    tabs: tabs.clone(),
                    align: format.align,
                    format: *format,
                    // The codec frames the letter in a paragraph of its own.
                    drop_cap: drop_cap.clone(),
                    ..Paragraph::default()
                }));
            }
            IrBlock::Heading {
                level,
                style,
                runs,
                format,
            } => {
                let depth = Bounded::<HeadingDepth>::new(level.get()).unwrap_or_else(|| {
                    self.warnings.approximated(UnsupportedFeature::HeadingLevel);
                    if level.get() == 0 {
                        Bounded::<HeadingDepth>::MIN
                    } else {
                        Bounded::<HeadingDepth>::MAX
                    }
                });
                out.push(Block::Paragraph(Paragraph {
                    role: ParagraphRole::Heading(depth),
                    style: style.clone(),
                    inlines: self.inlines(runs),
                    align: format.align,
                    format: *format,
                    ..Paragraph::default()
                }));
            }
            IrBlock::ListItem { .. } => {
                let list = self.mint_list();
                self.list_item(block, list, Count::ZERO, out);
            }
            IrBlock::Table {
                merged,
                rows,
                rules,
                columns,
                place,
            } => {
                if merged.as_bool() {
                    self.warnings.approximated(UnsupportedFeature::MergedCells);
                }
                let rows = rows
                    .iter()
                    .map(|row| TableRow {
                        cells: row
                            .cells
                            .iter()
                            .map(|cell| {
                                if cell.styled == OwnStyle::Styled {
                                    self.warnings
                                        .unsupported(UnsupportedFeature::CellFormatting);
                                }
                                let mut blocks = self.blocks(&cell.blocks);
                                // Word requires a paragraph in every cell.
                                if blocks.is_empty() {
                                    blocks.push(Block::Paragraph(Paragraph::default()));
                                }
                                TableCell {
                                    fill: cell.fill,
                                    border: cell.border,
                                    blocks,
                                    ..TableCell::default()
                                }
                            })
                            .collect(),
                        role: row.role,
                        min_height: row.min_height,
                        cant_split: row.cant_split,
                    })
                    .collect();
                out.push(Block::Table(Table {
                    columns: columns.clone(),
                    rows,
                    rules: *rules,
                    place: *place,
                }));
            }
            IrBlock::CodeBlock { lang, text } => {
                if lang.is_some() {
                    self.warnings.unsupported(UnsupportedFeature::CodeLanguage);
                }
                let mut inlines = Vec::new();
                for (at, line) in text.split('\n').enumerate() {
                    if at > 0 {
                        inlines.push(Inline::Break(BreakKind::Line));
                    }
                    if !line.is_empty() {
                        inlines.push(Inline::Run(Run::plain(line)));
                    }
                }
                out.push(Block::Paragraph(Paragraph {
                    role: ParagraphRole::Code,
                    inlines,
                    ..Paragraph::default()
                }));
            }
            IrBlock::Image(image) => self.image(image, out),
            IrBlock::PageBreak => out.push(Block::Paragraph(Paragraph {
                inlines: vec![Inline::Break(BreakKind::Page)],
                ..Paragraph::default()
            })),
            IrBlock::HRule => self
                .warnings
                .unsupported(UnsupportedFeature::HorizontalRule),
            IrBlock::Toc => self
                .warnings
                .unsupported(UnsupportedFeature::TableOfContents),
        }
    }

    /// The inlines of one paragraph. A thread opens where its first run
    /// starts and closes where its last run ends, so a comment anchors on
    /// the runs that name it.
    fn inlines(&mut self, runs: &[IrRun]) -> Vec<Inline> {
        let mut out = Vec::new();
        let mut open: Vec<Pos<IrThread>> = Vec::new();
        for run in runs {
            open.retain(|thread| {
                let keeps = run.comments.contains(thread);
                if !keeps {
                    out.push(Inline::CommentEnd(thread_id(*thread)));
                }
                keeps
            });
            for thread in &run.comments {
                if !open.contains(thread) && self.ir.comments.get(thread.to_usize()).is_some() {
                    out.push(Inline::CommentStart(thread_id(*thread)));
                    open.push(*thread);
                }
            }
            if !run.text.is_empty() {
                let word = self.run(run);
                // A peer writes a target straight into the document. One the
                // host would not open leaves as its text alone, and so does
                // one longer than a copy writes (`PROSE-IO-148`).
                let link = run.link.as_ref().filter(|url| {
                    crate::link::openable(url) && crate::link::within_href_max(url.size())
                });
                out.push(match link {
                    Some(url) => Inline::Link(Link {
                        target: LinkTarget::External(url.clone()),
                        runs: vec![word],
                    }),
                    None => Inline::Run(word),
                });
            }
            if let Some(ordinal) = run.footnote_ref {
                out.push(Inline::NoteCall(
                    NoteKind::Footnote,
                    WordId::new(ordinal.get()),
                ));
            }
        }
        out.extend(
            open.into_iter()
                .map(|thread| Inline::CommentEnd(thread_id(thread))),
        );
        out
    }

    fn run(&mut self, run: &IrRun) -> Run {
        let position = match (run.superscript, run.subscript) {
            (Superscript::Raised, Subscript::Lowered) => {
                self.warnings.approximated(UnsupportedFeature::Subscript);
                VerticalPosition::Superscript
            }
            (Superscript::Raised, Subscript::Level) => VerticalPosition::Superscript,
            (Superscript::Level, Subscript::Lowered) => VerticalPosition::Subscript,
            (Superscript::Level, Subscript::Level) => VerticalPosition::Baseline,
        };
        let font = (run.code == InlineCode::Code).then(|| {
            self.warnings.approximated(UnsupportedFeature::InlineCode);
            CODE_FONT.to_owned()
        });
        if run.carries_look() {
            self.warnings.unsupported(UnsupportedFeature::Styling);
        }
        if run.cross_ref.as_bool() {
            self.warnings
                .unsupported(UnsupportedFeature::CrossReference);
        }
        Run {
            text: run.text.clone(),
            style: run.style.clone(),
            format: RunFormat {
                bold: run.bold,
                italic: if run.italic == Slant::Italic {
                    Slant::Italic
                } else {
                    Slant::Upright
                },
                underline: if run.underline == Underline::Underlined {
                    Underline::Underlined
                } else {
                    Underline::Plain
                },
                strike: if run.strikethrough == Strikethrough::Struck {
                    Strikethrough::Struck
                } else {
                    Strikethrough::Plain
                },
                casing: run.casing,
                position,
                font,
                ..RunFormat::default()
            },
            revision: self.revision(run),
        }
    }

    /// The tracked change a run carries. A Word run carries one, so a run
    /// both inserted and deleted keeps its deletion, which decides whether
    /// the text survives an acceptance.
    fn revision(&mut self, run: &IrRun) -> Option<Revision> {
        let change = match (run.insertion, run.deletion) {
            (Some(_), Some(deletion)) => {
                self.warnings.approximated(UnsupportedFeature::Suggestion);
                deletion
            }
            (Some(change), None) | (None, Some(change)) => change,
            (None, None) => return None,
        };
        let suggestion = self.ir.suggestions.get(change.to_usize())?;
        Some(Revision {
            kind: match suggestion.kind {
                SuggestionKind::Insertion => RevisionKind::Insertion,
                SuggestionKind::Deletion => RevisionKind::Deletion,
            },
            id: WordId::new(Pos::<IrChange>::get(change)),
            author: author_name(suggestion.author.as_ref()),
            date: suggestion.date.map(|utc| self.word_date(utc)),
        })
    }

    /// One Word comment per body of each thread: the opening body takes the
    /// thread's id, and each reply names it as its parent.
    fn comments(&self) -> Vec<Comment> {
        let mut out = Vec::new();
        let mut next = u32::try_from(self.ir.comments.len()).unwrap_or(u32::MAX);
        for (at, thread) in self.ir.comments.iter().enumerate() {
            let root = thread_id(Pos::<IrThread>::from_usize(at));
            let state = match thread.resolved {
                ThreadState::Open => CommentState::Open,
                ThreadState::Resolved => CommentState::Resolved,
            };
            for (index, reply) in thread.replies.iter().enumerate() {
                let (id, parent) = if index == 0 {
                    (root, None)
                } else {
                    let id = WordId::new(next);
                    next = next.saturating_add(1);
                    (id, Some(root))
                };
                out.push(Comment {
                    id,
                    author: author_name(reply.author.as_ref()),
                    date: reply.created_at.map(|utc| self.word_date(utc)),
                    paragraphs: reply
                        .text
                        .split('\n')
                        .map(|line| Paragraph {
                            inlines: if line.is_empty() {
                                Vec::new()
                            } else {
                                vec![Inline::Run(Run::plain(line))]
                            },
                            ..Paragraph::default()
                        })
                        .collect(),
                    parent,
                    state,
                });
            }
        }
        out
    }
}

/// The name a Word annotation carries: the author's display name, or none.
fn author_name(name: Option<&ambre_core::Validated<ambre_core::DisplayName>>) -> String {
    name.map(|name| name.as_str().to_owned())
        .unwrap_or_default()
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "word_write_tests.rs"]
mod tests;

/// The Word paragraph of the line of a band (`PROSE-IO-165`).
fn band(band: &crate::IrBand) -> Vec<Block> {
    let inlines = band
        .parts
        .iter()
        .map(|part| match part {
            crate::IrBandPart::Text(text) => Inline::Run(Run::plain(text.clone())),
            crate::IrBandPart::Field(kind) => Inline::Field(ambre_docx::model::Field {
                kind: *kind,
                format: RunFormat::default(),
                shown: String::new(),
            }),
        })
        .collect();
    vec![Block::Paragraph(Paragraph {
        align: band.align,
        inlines,
        ..Paragraph::default()
    })]
}

/// The picture `image` as a frame at the top of the paragraph `next`, whose
/// text runs beside it (`PROSE-IO-203`).
///
/// `None` when the frame cannot say what the document holds. A frame has no
/// caption, and stands on a side of a paragraph or a heading. The
/// picture then stands alone on its lines (`PROSE-IO-205`).
fn beside_next(image: &IrImage, next: Option<&IrBlock>) -> Option<Image> {
    let IrImageWrap::Beside(distance) = image.wrap else {
        return None;
    };
    let side = match image.align {
        IrImageAlign::Block | IrImageAlign::Left => Side::Left,
        IrImageAlign::Right => Side::Right,
        IrImageAlign::Center => return None,
    };
    let text = matches!(
        next,
        Some(IrBlock::Paragraph { drop_cap: None, .. } | IrBlock::Heading { .. })
    );
    if !text || !image.caption.as_str().is_empty() || image.indent.get() > 0.0 {
        return None;
    }
    let bytes = image.bytes.as_ref()?;
    Some(Image {
        description: image.alt.clone(),
        width: image.width,
        height: image.height,
        format: bytes.format,
        bytes: bytes.data.clone(),
        place: None,
        beside: Some(Beside { side, distance }),
    })
}
