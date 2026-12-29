//! The inline marks of a block's text, read as byte ranges the shaper
//! styles (`features/ambre-spec-prose-inline-styles.md section 3`).

use crate::logic::document::CARRIER;
use crate::logic::document::mark::{self, MarkRoot};
use crate::logic::layout::fonts;
use ambre_core::Flag as _;
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Pos;
use ambre_core::{Byte, Weight};
use ambre_draw::BundledFamily;
use loro::{LoroText, LoroValue, TextDelta};
use std::sync::Arc;

/// A byte range of a block's text and the inline marks the shaper reads on
/// it. A mark changes the glyphs (`PROSE-UI-207`, `PROSE-UI-210`), draws a
/// line across them (`PROSE-UI-209`), or fills the box under them
/// (`PROSE-UI-280`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkedSpan {
    pub start: Pos<Byte>,
    pub end: Pos<Byte>,
    /// Bold, regular over a bold style, or `None` for the weight of the
    /// block (`PROSE-IO-161`).
    pub bold: Option<Weight>,
    /// Italic, upright over an italic style, or `None` for the slant of the
    /// block. The two lines below read alike (`PROSE-FEAT-544`).
    pub italic: Option<ambre_core::Slant>,
    pub underline: Option<ambre_core::Underline>,
    pub strike: Option<ambre_core::Strikethrough>,
    /// Capitals drawn over the text as typed (`PROSE-IO-164`).
    pub casing: ambre_core::Casing,
    /// The size the span is set in, over the size of its block.
    pub size: Option<ambre_core::FontSize>,
    /// The shipped face the family of the span resolves to (`PROSE-108`).
    pub family: Option<BundledFamily>,
    /// The colour of the glyphs, over the ink of the page.
    pub ink: Option<ambre_core::Rgba>,
    /// The colour of the box under the glyphs.
    pub highlight: Option<ambre_core::Rgba>,
    /// Whether the span is code. It draws nothing: text typed after it keeps
    /// its characters (`PROSE-FEAT-480`).
    pub kind: TextKind,
    /// The number of the footnote the span calls. The call is the first
    /// character of the span (`PROSE-UI-649`).
    pub call: Option<ambre_core::Ordinal<crate::message::FootnoteCall>>,
    /// What each cross reference of the span is drawn as (`PROSE-UI-686`).
    pub reference: Option<ShownRef>,
}

/// The text a cross reference is drawn as. It may be a heading of the
/// document, so `Debug` prints its length alone.
#[derive(Clone, PartialEq, Eq)]
pub struct ShownRef(Arc<str>);

impl ShownRef {
    /// The reference drawn as `shown`.
    #[must_use]
    pub const fn new(shown: Arc<str>) -> Self {
        Self(shown)
    }

    /// The text drawn.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for ShownRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        ambre_core::RedactedChars::of(&self.0).fmt(f)
    }
}

ambre_core::define_flag! {
    /// Whether a text is prose or code, whose characters stay as typed.
    pub enum TextKind {
        /// Text a person reads, set in the typography of its language.
        Prose,
        /// Text a machine reads.
        Code,
    }
}

/// The kind text typed at `at` takes from the marks: each expands after its
/// range (`ambre-spec-prose-schema.md section 3`).
pub(crate) fn kind_after(marks: &[MarkedSpan], at: Pos<Byte>) -> TextKind {
    marks
        .iter()
        .find(|mark| mark.kind == TextKind::Code && mark.start < at && at <= mark.end)
        .map_or(TextKind::Prose, |mark| mark.kind)
}

impl MarkedSpan {
    /// Whether the span carries any mark the shaper reads.
    #[must_use]
    pub fn is_marked(&self) -> bool {
        self.bold.is_some()
            || self.italic.is_some()
            || self.underline.is_some()
            || self.strike.is_some()
            || self.casing.as_bool()
            || self.size.is_some()
            || self.family.is_some()
            || self.ink.is_some()
            || self.highlight.is_some()
            || self.kind.as_bool()
            || self.call.is_some()
            || self.reference.is_some()
    }
}

/// The marks of a paragraph style that a shaped text takes by span.
const LINED: [MarkRoot; 4] = [
    MarkRoot::Ink,
    MarkRoot::Highlight,
    MarkRoot::Underline,
    MarkRoot::Strike,
];

/// The text of a block and the spans of it that carry a mark the shaper
/// reads, in one walk over its runs.
///
/// A run under a character style takes each mark of the style it does not
/// carry itself (`PROSE-FEAT-362`). A value that fails its grammar is
/// dropped: the write path refused it already (`PROSE-FEAT-022`), so it came
/// from a build that wrote it wrong.
///
/// `paragraph` is the style of the block. Its colours and its lines go to every
/// run that names none (`PROSE-FEAT-020`): a shaped text takes them by span
/// alone. Its size, its font and its weight are defaults of the shape instead.
///
/// `shown` answers what a reference is drawn as, from the value its mark
/// stores. A caller that draws nothing answers `None`.
#[must_use]
pub fn marked_text(
    text: &LoroText,
    sheet: &crate::logic::document::sheet::StyleSheet,
    paragraph: Option<&crate::message::StyleId>,
    shown: &dyn Fn(&str) -> Option<ShownRef>,
) -> (String, Vec<MarkedSpan>) {
    let mut out = String::new();
    let mut spans = Vec::new();
    let mut lined = paragraph
        .map(|style| sheet.marks_of(style))
        .unwrap_or_default();
    lined.retain(|key, _| LINED.iter().any(|root| root.as_str() == key.as_str()));
    for delta in text.to_delta() {
        let TextDelta::Insert { insert, attributes } = delta else {
            continue;
        };
        // The marks of the character style of the run, under its own.
        let mut styled = match attributes
            .as_ref()
            .and_then(|marks| marks.get(MarkRoot::CharStyle.as_str()))
        {
            Some(LoroValue::String(id)) if !sheet.is_empty() => {
                sheet.marks_of(&crate::message::StyleId::new(id.to_string()))
            }
            _ => crate::logic::document::sheet::StyleMarks::new(),
        };
        crate::logic::document::sheet::lay_under(&mut styled, &lined);
        let own = |key: &str| {
            attributes
                .as_ref()
                .and_then(|marks| marks.get(key))
                .filter(|value| !matches!(value, LoroValue::Null))
        };
        // A flag mark is on when present with a value: an unmarked range may
        // keep the key with a null (`ambre-spec-prose-schema.md section 3`).
        let on = |key: &str| own(key).is_some() || styled.contains_key(key);
        // The property `root` turns on: on, off, or named by no level here.
        // The mark that turns it on wins over the one that turns it off, and
        // the text wins over its style (`PROSE-FEAT-544`).
        let turned = |root: MarkRoot| {
            let named = |root: MarkRoot, own_marks: bool| match own_marks {
                true => own(root.as_str()).is_some(),
                false => styled.contains_key(root.as_str()),
            };
            [true, false].into_iter().find_map(|level| {
                if named(root, level) {
                    Some(true)
                } else {
                    root.off().filter(|off| named(*off, level)).map(|_| false)
                }
            })
        };
        let text_of = |root: MarkRoot| match own(root.as_str()) {
            Some(LoroValue::String(value)) => Some(value.to_string()),
            Some(_) => None,
            None => styled
                .get(root.as_str())
                .map(|value| value.as_str().to_owned()),
        };
        let span = MarkedSpan {
            start: Pos::<Byte>::from_usize(out.len()),
            end: Pos::<Byte>::from_usize(out.len() + insert.len()),
            bold: turned(MarkRoot::Bold).map(Weight::from_bool),
            italic: turned(MarkRoot::Italic).map(ambre_core::Slant::from_bool),
            underline: turned(MarkRoot::Underline).map(ambre_core::Underline::from_bool),
            strike: turned(MarkRoot::Strike).map(ambre_core::Strikethrough::from_bool),
            casing: ambre_core::Casing::from_bool(on(MarkRoot::Caps.as_str())),
            size: text_of(MarkRoot::FontSize).and_then(|raw| mark::read_font_size(&raw)),
            family: text_of(MarkRoot::FontFamily)
                .filter(|label| !label.is_empty())
                .map(|label| fonts::resolve(&ambre_core::FontFamily::from_label(&label))),
            ink: text_of(MarkRoot::Ink).and_then(|raw| mark::parse_color(&raw).ok()),
            highlight: text_of(MarkRoot::Highlight).and_then(|raw| mark::parse_color(&raw).ok()),
            kind: TextKind::from_bool(on(MarkRoot::Code.as_str())),
            // The plan of the notes knows the number, not the text.
            call: None,
            reference: match own(MarkRoot::CrossRef.as_str()) {
                Some(LoroValue::String(value)) if insert.contains(CARRIER) => shown(value),
                _ => None,
            },
        };
        out.push_str(&insert);
        if span.is_marked() {
            spans.push(span);
        }
    }
    (out, spans)
}
