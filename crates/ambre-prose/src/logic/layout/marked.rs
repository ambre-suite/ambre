//! The inline marks of a block's text, read as byte ranges the shaper
//! styles (`features/ambre-spec-prose-inline-styles.md section 3`).

use crate::logic::document::mark::{self, MarkRoot};
use crate::logic::layout::fonts;
use ambre_core::Flag as _;
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Pos;
use ambre_core::{Byte, Weight};
use ambre_draw::BundledFamily;
use loro::{LoroText, LoroValue, TextDelta};

/// A byte range of a block's text and the inline marks the shaper reads on
/// it. A mark changes the glyphs (`PROSE-UI-207`, `PROSE-UI-210`), draws a
/// line across them (`PROSE-UI-209`), or fills the box under them
/// (`PROSE-UI-280`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkedSpan {
    pub start: Pos<Byte>,
    pub end: Pos<Byte>,
    pub bold: Weight,
    pub italic: ambre_core::Slant,
    pub underline: ambre_core::Underline,
    pub strike: ambre_core::Strikethrough,
    /// The size the span is set in, over the size of its block.
    pub size: Option<ambre_core::FontSize>,
    /// The shipped face the family of the span resolves to (`PROSE-108`).
    pub family: Option<BundledFamily>,
    /// The colour of the glyphs, over the ink of the page.
    pub ink: Option<ambre_core::Rgba>,
    /// The colour of the box under the glyphs.
    pub highlight: Option<ambre_core::Rgba>,
}

impl MarkedSpan {
    /// Whether the span carries any mark the shaper reads.
    #[must_use]
    pub fn is_marked(&self) -> bool {
        self.bold.as_bool()
            || self.italic.as_bool()
            || self.underline.as_bool()
            || self.strike.as_bool()
            || self.size.is_some()
            || self.family.is_some()
            || self.ink.is_some()
            || self.highlight.is_some()
    }
}

/// The text of a block and the spans of it that carry a mark the shaper
/// reads, in one walk over its runs.
///
/// A value that fails its grammar is dropped: the write path refused it
/// already (`PROSE-FEAT-022`), so it came from a build that wrote it wrong.
#[must_use]
pub fn marked_text(text: &LoroText) -> (String, Vec<MarkedSpan>) {
    let mut out = String::new();
    let mut spans = Vec::new();
    for delta in text.to_delta() {
        let TextDelta::Insert { insert, attributes } = delta else {
            continue;
        };
        // A flag mark is on when present with a value: an unmarked range may
        // keep the key with a null (`ambre-spec-prose-schema.md section 3`).
        let on = |key: &str| {
            attributes
                .as_ref()
                .and_then(|marks| marks.get(key))
                .is_some_and(|value| !matches!(value, LoroValue::Null))
        };
        let text_of = |root: MarkRoot| match attributes.as_ref()?.get(root.as_str())? {
            LoroValue::String(value) => Some(value.to_string()),
            _ => None,
        };
        let span = MarkedSpan {
            start: Pos::<Byte>::from_usize(out.len()),
            end: Pos::<Byte>::from_usize(out.len() + insert.len()),
            bold: Weight::from_bool(on("b")),
            italic: ambre_core::Slant::from_bool(on("i")),
            underline: ambre_core::Underline::from_bool(on("u")),
            strike: ambre_core::Strikethrough::from_bool(on("s")),
            size: text_of(MarkRoot::FontSize).and_then(|raw| mark::read_font_size(&raw)),
            family: text_of(MarkRoot::FontFamily)
                .filter(|label| !label.is_empty())
                .map(|label| fonts::resolve(&ambre_core::FontFamily::from_label(&label))),
            ink: text_of(MarkRoot::Ink).and_then(|raw| mark::parse_color(&raw).ok()),
            highlight: text_of(MarkRoot::Highlight).and_then(|raw| mark::parse_color(&raw).ok()),
        };
        out.push_str(&insert);
        if span.is_marked() {
            spans.push(span);
        }
    }
    (out, spans)
}
