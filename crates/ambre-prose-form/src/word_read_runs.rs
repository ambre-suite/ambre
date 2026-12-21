//! The Word reader's runs. It reads the inline content of a paragraph into
//! runs of the form, with their marks, links, dates and tracked changes. It
//! also reads the notes those runs call.

use crate::word_read::{MAX_OPEN_THREADS, OpenThreads, Reader, display_name, note_key};
use crate::{
    FormConstruct, FormOutcome, IrBlock, IrChange, IrFootnote, IrImage, IrImageBytes, IrLook,
    IrRun, IrSuggestion, Subscript, SuggestionKind, Superscript, UnsupportedFeature,
};
use ambre_core::Count;
use ambre_core::index::Pos;
use ambre_core::{Alpha, Authored, FontFamily, Instant, Slant, Strikethrough, Underline};
use ambre_docx::WordConstruct;
use ambre_docx::WordDocument;
use ambre_docx::model::WordDate;
use ambre_docx::model::{Block, Inline, LinkTarget, NoteKind, RevisionKind, Run, VerticalPosition};

impl Reader<'_> {
    /// The runs of `inlines`. A picture in the line is moved to `images`.
    pub(super) fn runs(&mut self, inlines: &[Inline], images: &mut Vec<IrBlock>) -> Vec<IrRun> {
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
    pub(super) fn date(&mut self, date: Option<WordDate>) -> Option<Instant<Authored>> {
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
    pub(super) fn plain(&self, text: &str) -> IrRun {
        IrRun {
            comments: self.open.clone(),
            ..IrRun::plain(text)
        }
    }

    pub(super) fn run(&mut self, run: &Run, link: Option<ambre_core::LinkUrl>) -> IrRun {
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
    pub(super) fn footnotes(&mut self, document: &WordDocument) -> Vec<IrFootnote> {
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
