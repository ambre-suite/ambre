//! The body of an element of a board or of a slide: the letters, the look of
//! each run, and the look of each paragraph.
//!
//! A board keeps the looks as marks on the letters. This is their plain form:
//! what the view paints, what an editor hands back, what a file format reads
//! and writes. A look states only what differs from the style of the element,
//! so a body with no look draws as one text in one style.

use crate::index::{Len, Pos, Span};
use crate::{
    Bounded, Bounds, Char, FontFamily, FontSize, OrderedStyle, Refusal, Rgba, Slant, Strikethrough,
    TextAlign, Underline, Weight, char_len,
};
use serde::{Deserialize, Serialize};

/// What one run sets over the style of its element. Each field is absent
/// where the run draws as the element does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunLook {
    pub weight: Option<Weight>,
    pub slant: Option<Slant>,
    pub underline: Option<Underline>,
    pub strike: Option<Strikethrough>,
    pub ink: Option<Rgba>,
    pub size: Option<FontSize>,
    pub family: Option<FontFamily>,
}

impl RunLook {
    /// Whether the run draws as its element does.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// Drop each field that `base` sets the same way. A switch turned on and
    /// off again thus leaves no look behind.
    pub fn drop_same(&mut self, base: &Self) {
        fn drop<T: PartialEq>(at: &mut Option<T>, base: &Option<T>) {
            if at == base {
                *at = None;
            }
        }
        drop(&mut self.weight, &base.weight);
        drop(&mut self.slant, &base.slant);
        drop(&mut self.underline, &base.underline);
        drop(&mut self.strike, &base.strike);
        drop(&mut self.ink, &base.ink);
        drop(&mut self.size, &base.size);
        drop(&mut self.family, &base.family);
    }

    /// Take from `new` each field in which it differs from `old`, and leave
    /// the others alone. Two authors who set two different fields of one run
    /// thus keep both.
    pub fn take_changes(&mut self, old: &Self, new: &Self) {
        fn take<T: Clone + PartialEq>(at: &mut Option<T>, old: &Option<T>, new: &Option<T>) {
            if old != new {
                at.clone_from(new);
            }
        }
        take(&mut self.weight, &old.weight, &new.weight);
        take(&mut self.slant, &old.slant, &new.slant);
        take(&mut self.underline, &old.underline, &new.underline);
        take(&mut self.strike, &old.strike, &new.strike);
        take(&mut self.ink, &old.ink, &new.ink);
        take(&mut self.size, &old.size, &new.size);
        take(&mut self.family, &old.family, &new.family);
    }
}

/// How deep an item of a list sits: zero for a top item. Nine levels, as a
/// slide of PowerPoint has.
pub enum ListLevel {}

impl Bounds for ListLevel {
    type Repr = u8;
    const MIN: u8 = 0;
    const MAX: u8 = 8;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ListLevel");
    const REFUSAL: Refusal = Refusal::new("a list level is zero to eight, not ", "");
}

/// How an item of a list is marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListKind {
    /// A bullet, whose shape follows the level.
    Bullet,
    /// A number, counted when the text is laid out and never stored.
    Ordered(OrderedStyle),
}

/// The list a paragraph is an item of.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListItem {
    pub kind: ListKind,
    pub level: Bounded<ListLevel>,
}

/// What one paragraph sets over the style of its element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ParagraphLook {
    pub align: Option<TextAlign>,
    pub list: Option<ListItem>,
}

impl ParagraphLook {
    /// Whether the paragraph is set as its element sets one.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// [`RunLook::take_changes`], for the fields of a paragraph.
    pub fn take_changes(&mut self, old: &Self, new: &Self) {
        if old.align != new.align {
            self.align = new.align;
        }
        if old.list != new.list {
            self.list = new.list;
        }
    }
}

/// The look of a letter no run covers.
static PLAIN: RunLook = RunLook {
    weight: None,
    slant: None,
    underline: None,
    strike: None,
    ink: None,
    size: None,
    family: None,
};

/// One paragraph of a body, cut where the look changes: what a format that
/// writes a text run by run walks.
pub struct BodyLine<'a> {
    pub look: ParagraphLook,
    /// The letters of each run, the closing break left out. An empty
    /// paragraph holds none.
    pub pieces: Vec<(&'a str, &'a RunLook)>,
}

/// The axis of the paragraphs of one body.
#[derive(PartialEq, Eq)]
pub enum BodyParagraph {}

impl crate::index::Axis for BodyParagraph {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("BodyParagraph");
}

/// A run of letters of one look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub len: Len<Char>,
    pub look: RunLook,
}

/// The body of an element.
///
/// Two bodies that draw alike compare equal: neighbours of one look are one
/// run, and the plain looks at the end are not listed. `Debug` prints the
/// length of the text alone (`ZK-006`).
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "BodyParts")]
pub struct Body {
    text: String,
    runs: Vec<Run>,
    paragraphs: Vec<ParagraphLook>,
}

/// The fields of a [`Body`] as a payload spells them. A payload comes from
/// any page, so the read goes through [`Body::from_parts`].
#[derive(Deserialize)]
struct BodyParts {
    text: String,
    runs: Vec<Run>,
    paragraphs: Vec<ParagraphLook>,
}

impl From<BodyParts> for Body {
    fn from(parts: BodyParts) -> Self {
        Self::from_parts(parts.text, parts.runs, parts.paragraphs)
    }
}

impl std::fmt::Debug for Body {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Body")
            .field("text", &crate::RedactedChars::of(&self.text))
            .field("runs", &self.runs)
            .field("paragraphs", &self.paragraphs)
            .finish()
    }
}

impl From<String> for Body {
    fn from(text: String) -> Self {
        Self {
            text,
            ..Self::default()
        }
    }
}

impl From<&str> for Body {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl Body {
    /// The body of `text` whose looks are `runs`, from the first letter on,
    /// and `paragraphs`, from the first paragraph on. A letter past the last
    /// run is plain, and so is a paragraph past the last look.
    #[must_use]
    pub fn from_parts(text: String, runs: Vec<Run>, paragraphs: Vec<ParagraphLook>) -> Self {
        let mut body = Self {
            text,
            runs,
            paragraphs,
        };
        let mut room = char_len(&body.text);
        for run in &mut body.runs {
            run.len = run.len.min(room);
            room = room.saturating_sub(run.len);
        }
        let count = body.text.split('\n').count();
        body.paragraphs.truncate(count);
        body.settle();
        body
    }

    /// Bring the looks to their one spelling.
    fn settle(&mut self) {
        self.runs.retain(|run| !run.len.is_zero());
        self.runs.dedup_by(|next, run| {
            let same = next.look == run.look;
            if same {
                run.len += next.len;
            }
            same
        });
        if self.runs.last().is_some_and(|run| run.look.is_plain()) {
            self.runs.pop();
        }
        while self.paragraphs.last().is_some_and(ParagraphLook::is_plain) {
            self.paragraphs.pop();
        }
    }

    /// The letters.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The letters, taken out of the body.
    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }

    /// Whether the body draws in the style of its element alone.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.runs.is_empty() && self.paragraphs.is_empty()
    }

    /// Whether no paragraph states a look.
    #[must_use]
    pub fn has_no_paragraph_look(&self) -> bool {
        self.paragraphs.is_empty()
    }

    /// Drop the look of a last paragraph that holds no letter. The document
    /// keeps a look on the letters, so it cannot hold that one.
    pub fn drop_unheld(&mut self) {
        if (self.text.is_empty() || self.text.ends_with('\n'))
            && self.paragraphs.len() == self.text.split('\n').count()
        {
            self.paragraphs.pop();
            self.settle();
        }
    }

    /// Each run that is not plain, with the letters it covers.
    pub fn runs(&self) -> impl Iterator<Item = (Span<Char>, &RunLook)> {
        self.runs
            .iter()
            .scan(Pos::<Char>::ZERO, |at, run| {
                let span = Span::<Char>::from_len(*at, run.len);
                *at = span.end;
                Some((span, &run.look))
            })
            .filter(|(_, look)| !look.is_plain())
    }

    /// Each paragraph: the letters it covers, its closing break left out, and
    /// its look.
    pub fn paragraphs(&self) -> impl Iterator<Item = (Span<Char>, &str, ParagraphLook)> {
        let mut looks = self.paragraphs.iter().copied();
        self.text
            .split('\n')
            .scan(Pos::<Char>::ZERO, move |at, text| {
                let span = Span::<Char>::from_len(*at, char_len(text));
                *at = span.end.next();
                Some((span, text, looks.next().unwrap_or_default()))
            })
    }

    /// Each paragraph with its letters cut run by run, in one pass.
    #[must_use]
    pub fn lines(&self) -> Vec<BodyLine<'_>> {
        let mut runs = self.runs.iter().map(|run| (run.len.to_usize(), &run.look));
        // A run past the last one covers every letter left.
        let rest = (usize::MAX, &PLAIN);
        let (mut left, mut look) = runs.next().unwrap_or(rest);
        let mut looks = self.paragraphs.iter().copied();
        self.text
            .split_inclusive('\n')
            .chain(self.text.ends_with('\n').then_some(""))
            .chain(self.text.is_empty().then_some(""))
            .map(|paragraph| {
                let mut pieces = Vec::new();
                let mut start = 0;
                for (at, c) in paragraph.char_indices() {
                    if left == 0 {
                        if start < at {
                            pieces.push((&paragraph[start..at], look));
                        }
                        start = at;
                        (left, look) = runs.next().unwrap_or(rest);
                    }
                    left -= 1;
                    if c == '\n' {
                        break;
                    }
                }
                let held = paragraph.strip_suffix('\n').unwrap_or(paragraph);
                if start < held.len() {
                    pieces.push((&held[start..], look));
                }
                BodyLine {
                    look: looks.next().unwrap_or_default(),
                    pieces,
                }
            })
            .collect()
    }

    /// The look at letter `at`, and where the run that holds it ends. A run
    /// with no end reaches past the last letter.
    #[must_use]
    pub fn run_at(&self, at: Pos<Char>) -> (RunLook, Option<Pos<Char>>) {
        let mut end = Pos::<Char>::ZERO;
        for run in &self.runs {
            end += run.len;
            if at < end {
                return (run.look.clone(), Some(end));
            }
        }
        (RunLook::default(), None)
    }

    /// The paragraph that holds letter `at`. A break belongs to the paragraph
    /// it closes.
    #[must_use]
    pub fn paragraph_at(&self, at: Pos<Char>) -> Pos<BodyParagraph> {
        let breaks = self
            .text
            .chars()
            .take(at.to_usize())
            .filter(|c| *c == '\n')
            .count();
        Pos::<BodyParagraph>::from_usize(breaks)
    }

    /// The look of paragraph `index`.
    #[must_use]
    pub fn paragraph(&self, index: Pos<BodyParagraph>) -> ParagraphLook {
        self.paragraphs
            .get(index.to_usize())
            .copied()
            .unwrap_or_default()
    }

    /// Change the look of each run with `change`, the plain ones left out. A
    /// file format states a size in units of its own.
    pub fn map_runs(&mut self, mut change: impl FnMut(&mut RunLook)) {
        for run in self.runs.iter_mut().filter(|run| !run.look.is_plain()) {
            change(&mut run.look);
        }
        self.settle();
    }

    /// Change the look of the letters of `span` with `change`.
    pub fn restyle(&mut self, span: Span<Char>, mut change: impl FnMut(&mut RunLook)) {
        let span = Span::<Char>::new(span.start, span.end.min(char_len(&self.text).as_end()));
        let mut runs = Vec::with_capacity(self.runs.len() + 2);
        let mut at = Pos::<Char>::ZERO;
        let mut push = |to: Pos<Char>, look: RunLook| {
            if at < to {
                runs.push(Run {
                    len: to.len_from(at),
                    look,
                });
                at = to;
            }
        };
        let end = char_len(&self.text).as_end();
        let mut from = Pos::<Char>::ZERO;
        while from < end {
            let (look, to) = self.run_at(from);
            let to = to.unwrap_or(end).min(end);
            push(span.start.min(to), look.clone());
            let held = span.end.min(to);
            if from.max(span.start) < held {
                let mut changed = look.clone();
                change(&mut changed);
                push(held, changed);
            }
            push(to, look);
            from = to;
        }
        self.runs = runs;
        self.settle();
    }

    /// Change the look of every paragraph `span` touches with `change`. A
    /// span with no letter touches the paragraph it stands in.
    pub fn realign(&mut self, span: Span<Char>, mut change: impl FnMut(&mut ParagraphLook)) {
        let first = self.paragraph_at(span.start).to_usize();
        let last = match span.last() {
            Some(last) if !span.is_empty() => self.paragraph_at(last).to_usize(),
            _ => first,
        };
        if self.paragraphs.len() <= last {
            self.paragraphs.resize(last + 1, ParagraphLook::default());
        }
        for look in self.paragraphs.iter_mut().take(last + 1).skip(first) {
            change(look);
        }
        self.settle();
    }

    /// The letters of `span` with their looks, and the looks of the paragraphs
    /// it touches.
    #[must_use]
    pub fn slice(&self, span: Span<Char>) -> Self {
        let within = |at: Pos<Char>| at.max(span.start).min(span.end);
        let mut end = Pos::<Char>::ZERO;
        let runs = self.runs.iter().map(|run| {
            let start = end;
            end += run.len;
            Run {
                len: within(end).len_from(within(start)),
                look: run.look.clone(),
            }
        });
        let first = self.paragraph_at(span.start).to_usize();
        Self::from_parts(
            self.text
                .chars()
                .skip(span.start.to_usize())
                .take(span.len().to_usize())
                .collect(),
            runs.collect(),
            self.paragraphs.iter().copied().skip(first).collect(),
        )
    }

    /// Put `insert` in the place of the letters of `span`, in the look
    /// `look`. A break it brings opens a paragraph with the look of the one
    /// it splits. A break it takes out joins two paragraphs under the look of
    /// the first.
    pub fn splice(&mut self, span: Span<Char>, insert: &str, look: RunLook) {
        let first = self.paragraph_at(span.start);
        let joined = self.paragraph_at(span.end).to_usize() - first.to_usize();
        let opened = insert.matches('\n').count();
        if self.paragraphs.len() > first.to_usize() {
            let held = self.paragraph(first);
            let from = first.to_usize() + 1;
            let to = (from + joined).min(self.paragraphs.len());
            self.paragraphs
                .splice(from..to, std::iter::repeat_n(held, opened));
        }

        let old = std::mem::take(&mut self.runs);
        let end = char_len(&self.text).as_end();
        let mut runs = Vec::with_capacity(old.len() + 2);
        let mut placed = Some(Run {
            len: char_len(insert),
            look,
        });
        let mut at = Pos::<Char>::ZERO;
        let tail = Run {
            len: end
                .saturating_sub(old.iter().fold(Len::ZERO, |sum, run| sum + run.len))
                .len_from(Pos::ZERO),
            look: RunLook::default(),
        };
        for run in old.into_iter().chain(std::iter::once(tail)) {
            let to = at + run.len;
            runs.push(Run {
                len: to.min(span.start).len_from(at.min(span.start)),
                look: run.look.clone(),
            });
            if to >= span.start {
                runs.extend(placed.take());
            }
            runs.push(Run {
                len: to.max(span.end).len_from(at.max(span.end)),
                look: run.look,
            });
            at = to;
        }
        self.runs = runs;

        let byte = |at: Pos<Char>| {
            self.text
                .char_indices()
                .nth(at.to_usize())
                .map_or(self.text.len(), |(byte, _)| byte)
        };
        let range = byte(span.start)..byte(span.end);
        self.text.replace_range(range, insert);
        self.settle();
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "body_tests.rs"]
mod tests;
