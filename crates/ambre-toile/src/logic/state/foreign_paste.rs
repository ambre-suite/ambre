//! What another application copied, pasted on the bare board, and the split of
//! a note into one note per line (`toile-clipboard`).
//!
//! A text lands as one note. A picture with no text beside it lands as a
//! dropped file does. A sheet and a word processor put a picture of the copied
//! content beside its text, so the text wins (`TOILE-355`).
//!
//! The markup module reads the HTML on the converter thread, into letters and
//! looks alone. No node of the page reaches the board, and no address it names
//! is fetched (`TOILE-357`).

use ambre_bus::Token;
use ambre_bus::interop::{Direction, InteropError};
use ambre_convert::{Conversion, ConvertError, Converted, PastedPicture};
use ambre_core::hash::HashSet;
use ambre_core::id::{Element, Id};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Board, Body, Char, Count, Elements, FontSize, Px, StopCause, char_len};
use kurbo::{Point, Size};
use loro::LoroValue;

use super::codec::{bin_of, body_text_or_seed, kind_of, store_size, stored_rect};
use super::file_jobs::{ToileFileJob, stopped};
use super::names::ElementKey;
use super::{ToileState, write_edits};
use crate::logic::body_merge::merge_body;
use crate::logic::command::{InitContent, ToileError, ToileEvent, ToileOutcome};
use crate::logic::document::body_marks;
use crate::message::{ElementCreation, ElementKind, ForeignPaste, ParagraphLook};

/// The most letters one pasted note takes (`ambre-spec-budgets.md`
/// section 6).
pub const PASTED_NOTE_MAX: Len<Char> = Len::<Char>::new(20_000);

/// The most notes one split makes (`ambre-spec-budgets.md` section 6).
pub const SPLIT_MAX: Count<Elements> = Count::<Elements>::new(200);

/// The side of a fresh note, in board units: what the Note tool draws.
const NOTE_SIDE: Px<Board> = Px::<Board>::new(120.0);
/// How much wider each larger note is.
const NOTE_STEP: Px<Board> = Px::<Board>::new(60.0);
/// The widest note a paste makes. A longer text makes it taller.
const NOTE_WIDEST: Px<Board> = Px::<Board>::new(480.0);
/// The tallest note a paste makes.
const NOTE_TALLEST: Px<Board> = Px::<Board>::new(4_800.0);
/// The inset of a note body on its two sides.
const NOTE_INSET: Px<Board> = Px::<Board>::new(32.0);
/// The letter size a pasted text stays readable at.
const READABLE: FontSize = FontSize::from_whole_points(12);
/// The room between two notes of a split.
const NOTE_GAP: Px<Board> = Px::<Board>::new(20.0);

/// Where a pasted picture or note lands, and the token its view waits on.
pub(super) struct PasteSpot {
    pub(super) at: Point,
    pub(super) correlate: Option<Token<ElementCreation>>,
}

/// Whether `text` holds nothing a reader sees.
fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// The letters another application gave, as a body: one kind of line break,
/// and no break after the last line. A sheet ends each range with one.
fn letters(text: &str) -> Body {
    let mut read = String::with_capacity(text.len());
    let mut after_return = false;
    for letter in text.chars() {
        if letter != '\n' || !after_return {
            let is_break = matches!(letter, '\r' | '\0');
            read.push(if is_break { '\n' } else { letter });
        }
        after_return = letter == '\r';
    }
    read.truncate(read.trim_end_matches('\n').len());
    read.into()
}

/// The size of a note that holds `body` at a readable letter size. The Logic
/// thread holds no font, so this is an estimate: the paint still shrinks a
/// text that comes out larger (`TOILE-UI-263`, `TOILE-363`).
fn note_size(body: &Body) -> Size {
    let lines: Vec<(f64, f64)> = body
        .lines()
        .into_iter()
        .map(|line| {
            let em = line
                .pieces
                .iter()
                .filter_map(|(_, look)| look.size)
                .map(|size| f64::from(size.points()))
                .fold(f64::from(READABLE.points()), f64::max);
            let halves: usize = line
                .pieces
                .iter()
                .flat_map(|(letters, _)| letters.chars())
                // An ideograph is as wide as the letter size, and a Latin
                // letter about half of it.
                .map(|c| if c >= '\u{2E80}' { 2 } else { 1 })
                .sum();
            (em, halves as f64 * em * 0.55)
        })
        .collect();
    let tall = |width: f64| {
        let inner = width - NOTE_INSET.get();
        let text: f64 = lines
            .iter()
            .map(|(em, wide)| (wide / inner).ceil().max(1.0) * em * 1.3)
            .sum();
        text + NOTE_INSET.get()
    };
    let mut width = NOTE_SIDE.get();
    while width < NOTE_WIDEST.get() && tall(width) > width {
        width += NOTE_STEP.get();
    }
    Size::new(width, tall(width).clamp(width, NOTE_TALLEST.get()))
}

/// The lines of `body` a split makes a note of, each with its looks and its
/// size. A blank
/// line makes none, and a line leaves its list: a note of one item is no list.
fn note_lines(body: &Body) -> Vec<(Body, Size)> {
    body.paragraphs()
        .filter(|(_, text, _)| !blank(text))
        .map(|(span, ..)| {
            let mut line = body.slice(span);
            line.realign(span_of(&line), |look: &mut ParagraphLook| look.list = None);
            let size = note_size(&line);
            (line, size)
        })
        .collect()
}

/// Every letter of `body`.
fn span_of(body: &Body) -> Span<Char> {
    Span::from_len(Pos::ZERO, char_len(body.text()))
}

/// An outcome that writes nothing and tells why.
fn refused(error: ToileError) -> ToileOutcome {
    ToileOutcome::display_only(vec![ToileEvent::Error(error)])
}

impl ToileState {
    /// Owe the converter thread the read of a pasted page, and write nothing
    /// yet. A text past the bound is refused before any module loads.
    pub(super) fn ask_foreign_page(
        &mut self,
        text: String,
        html: String,
        spot: PasteSpot,
    ) -> ToileOutcome {
        if char_len(&text) > PASTED_NOTE_MAX {
            return refused(ToileError::NoteTooLong);
        }
        let (conversion, job) = if blank(&text) {
            // The host hands a picture alone on the clipboard as a page that
            // holds it (`UI-THREAD-090`).
            (
                Conversion::ReadHtml { html: html.clone() },
                ToileFileJob::ForeignPicture { html, spot },
            )
        } else {
            (
                Conversion::ReadHtmlBody { html },
                ToileFileJob::ForeignNote { text, spot },
            )
        };
        self.file_jobs
            .ask(ambre_bus::next_request(), conversion, job);
        ToileOutcome::display_only(Vec::new())
    }

    /// Land the text of a pasted page. A page the module could not read, or
    /// that holds no letter, lands its plain text (`TOILE-354`).
    pub(super) fn land_foreign_note(
        &mut self,
        answer: Result<Converted, ConvertError>,
        text: &str,
        spot: PasteSpot,
    ) -> ToileOutcome {
        let body = match answer {
            Ok(Converted::Body(body)) if !blank(body.text()) => {
                // A picture left out at the end of the page leaves its line.
                let kept = body.text().trim_end_matches('\n');
                body.slice(Span::from_len(Pos::ZERO, char_len(kept)))
            }
            _ => letters(text),
        };
        self.paste_note(body, spot)
    }

    /// Land the picture of a pasted page through the path of a dropped file
    /// (`TOILE-356`). A page with no picture file may still hold letters its
    /// clipboard gave no plain text of, so its text is read next.
    pub(super) fn land_foreign_picture(
        &mut self,
        answer: Result<Converted, ConvertError>,
        html: String,
        spot: PasteSpot,
    ) -> ToileOutcome {
        let items = match answer {
            Ok(Converted::Pasted(items)) => items,
            other => {
                let cause = match other {
                    Err(error) => stopped(error),
                    Ok(_) => InteropError::Stopped(StopCause::ConverterAnswered),
                };
                return Self::interop_failed(Direction::Import, cause);
            }
        };
        match ambre_convert::first_picture(&items) {
            Some(PastedPicture::Whole(file)) => self.import_image_bytes(&file.into_role(), spot.at),
            Some(PastedPicture::TooLarge) => refused(ToileError::PastedPictureTooLarge),
            None => {
                self.file_jobs.ask(
                    ambre_bus::next_request(),
                    Conversion::ReadHtmlBody { html },
                    ToileFileJob::ForeignNote {
                        text: String::new(),
                        spot,
                    },
                );
                ToileOutcome::display_only(Vec::new())
            }
        }
    }

    /// Land what `content` holds without a converter module: letters, or a
    /// page whose module did not load for `cause` (`TOILE-354`).
    pub fn paste_unconverted(
        &mut self,
        content: ForeignPaste,
        at: Point,
        correlate: Option<Token<ElementCreation>>,
        cause: StopCause,
    ) -> ToileOutcome {
        let body = match content {
            ForeignPaste::Letters(body) if body.is_plain() => letters(body.text()),
            ForeignPaste::Letters(body) => body,
            ForeignPaste::Page { text, .. } if blank(&text) => {
                return Self::interop_failed(Direction::Import, InteropError::Stopped(cause));
            }
            ForeignPaste::Page { text, .. } => letters(&text),
        };
        self.paste_note(body, PasteSpot { at, correlate })
    }

    /// Land `body` as one note centred on `spot`, in one undo step
    /// (`TOILE-366`).
    fn paste_note(&mut self, body: Body, spot: PasteSpot) -> ToileOutcome {
        if blank(body.text()) {
            return refused(ToileError::NothingToPaste);
        }
        if char_len(body.text()) > PASTED_NOTE_MAX {
            return refused(ToileError::NoteTooLong);
        }
        let size = note_size(&body);
        self.create_element(
            ElementKind::Sticky,
            spot.at - size.to_vec2() / 2.0,
            size,
            InitContent::Text(body),
            None,
            spot.correlate,
        )
    }

    /// Make one note of each line of the note `id`, in one undo step
    /// (`TOILE-360`). The note keeps its first line, so what joins it stays:
    /// its arrows, its comments and a letter a peer types there meanwhile. The
    /// others land beside it in its style.
    pub(super) fn split_note(&mut self, id: &Id<Element>) -> ToileOutcome {
        let Some(em) = self.element_map(id) else {
            return self.err_no_element(id);
        };
        if kind_of(&em) != ElementKind::Sticky {
            return refused(ToileError::ContentKindMismatch);
        }
        let Some(text) = body_text_or_seed(&em).filter(|_| !self.lock_over(id).is_locked()) else {
            return ToileOutcome::display_only(Vec::new());
        };
        let stored = body_marks::read(&text);
        let lines = note_lines(&stored);
        let count = lines.len();
        if count < 2 {
            return ToileOutcome::display_only(Vec::new());
        }
        if Count::<Elements>::of(count) > SPLIT_MAX {
            return refused(ToileError::TooManyNotes);
        }
        // A session out of fresh ids refuses the whole split, before any
        // write.
        let mut ids = Some(self.counter);
        for _ in 1..count {
            ids = ids.and_then(ambre_core::IdCounter::next);
        }
        if ids.is_none() {
            return refused(ToileError::IdsExhausted);
        }

        let mut cell = Size::ZERO;
        for (_, size) in &lines {
            cell = Size::new(cell.width.max(size.width), cell.height.max(size.height));
        }
        let columns = (count as f64).sqrt().ceil();
        let corner = stored_rect(&em).origin();
        let style = bin_of(&em, ElementKey::Style);

        let mut notes = vec![id.clone()];
        for (rank, (line, size)) in (0_u32..).zip(lines) {
            // The first line stays in the note itself.
            if rank == 0 {
                let (merged, edits) = merge_body(&stored, &stored, &line);
                let _ = write_edits(&text, &edits);
                let _ = body_marks::write(&text, &merged);
                store_size(&em, size);
                self.update_bounds(id, &em);
                continue;
            }
            let rank = f64::from(rank);
            let step = Size::new(rank % columns, (rank / columns).floor());
            let at = Point::new(
                corner.x + step.width * (cell.width + NOTE_GAP.get()),
                corner.y + step.height * (cell.height + NOTE_GAP.get()),
            );
            let Ok(note) = self.create_element_inner(
                ElementKind::Sticky,
                at,
                size,
                InitContent::Text(line),
                None,
            ) else {
                continue;
            };
            if let Some((em, style)) = self.element_map(&note).zip(style.as_ref()) {
                let _ = em.insert(ElementKey::Style, LoroValue::Binary(style.clone().into()));
            }
            notes.push(note);
        }
        self.recompute_groups();
        // Each new note joins the frame it lands in, like a drop
        // (`TOILE-341`). The first note stays where it was.
        self.settle_in_frames(notes.get(1..).unwrap_or_default(), &HashSet::default());
        self.doc.commit();
        self.emit_with_update(vec![ToileEvent::NoteSplit(notes), self.viewport_event()])
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "foreign_paste_tests.rs"]
mod tests;
