//! The text both readers build: letters, the look of each run and of each
//! paragraph, whatever file spelled them.
//!
//! A reader resolves each run through its chain, so a run here states a whole
//! look. The text takes the look of its first visible run as its own, and
//! each other run keeps what differs from it.

use ambre_core::cell::CellVAlign;
use ambre_core::index::Len;
use ambre_core::{
    Body, Char, FontFamily, FontSize, ListItem, ListKind, ParagraphLook, PrintLength, Pt, Rgba,
    Run, RunLook, Slant, Strikethrough, TextAlign, Underline, Weight, char_len,
};

use super::package::DEFAULT_TEXT_SIZE;
use super::style::RunStyle;
use crate::model::TextBody;

/// A break of a line inside a paragraph, as a [`TextBody`] spells it.
pub(super) const LINE_BREAK: &str = "\u{2028}";

/// What a file sets before a paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    /// Nothing: a plain paragraph.
    Plain,
    /// The marker of an item.
    Item(ListKind),
}

/// A text a reader writes, from its first paragraph on.
#[derive(Default)]
pub(super) struct TextBuilder {
    text: String,
    /// The look of each run, `None` for a break that closes no run.
    runs: Vec<(Len<Char>, Option<RunStyle>)>,
    paragraphs: Vec<(TextAlign, Option<ListItem>)>,
    /// The look of the first run a reader of the text sees.
    first: Option<RunStyle>,
}

impl TextBuilder {
    /// Open a paragraph. It ends the one before it.
    pub(super) fn paragraph(&mut self, align: TextAlign, list: Option<ListItem>) {
        if !self.paragraphs.is_empty() {
            self.text.push('\n');
            match self.runs.last_mut() {
                Some((len, _)) => *len += char_len("\n"),
                None => self.runs.push((char_len("\n"), None)),
            }
        }
        self.paragraphs.push((align, list));
    }

    /// Add the run `text` in the look `style`.
    pub(super) fn run(&mut self, text: &str, style: RunStyle) {
        if self.first.is_none() && !text.trim().is_empty() {
            self.first = Some(style.clone());
        }
        self.text.push_str(text);
        self.runs.push((char_len(text), Some(style)));
    }

    /// The text, each size drawn at `scale`, or `None` when it has no
    /// character to show. An item with no letter shows no marker in a slide,
    /// so it lands as a plain paragraph.
    pub(super) fn finish(
        self,
        anchor: CellVAlign,
        inset: PrintLength<Pt>,
        scale: f32,
    ) -> Option<TextBody> {
        let first = self.first?;
        let base = whole_look(&first, scale);
        let align = self.paragraphs.first().map_or(TextAlign::Left, |p| p.0);
        let runs = self
            .runs
            .into_iter()
            .map(|(len, style)| {
                let mut look = style.map_or_else(RunLook::default, |s| whole_look(&s, scale));
                look.drop_same(&base);
                Run { len, look }
            })
            .collect();
        let paragraphs = self
            .paragraphs
            .into_iter()
            .zip(self.text.split('\n'))
            .map(|((own, list), letters)| ParagraphLook {
                align: (own != align).then_some(own),
                list: list.filter(|_| !letters.trim().is_empty()),
            })
            .collect();
        Some(TextBody {
            text: Body::from_parts(self.text, runs, paragraphs),
            typeface: first.typeface.unwrap_or_default(),
            size: PrintLength::<Pt>::new(first.size.unwrap_or(DEFAULT_TEXT_SIZE).get() * scale),
            colour: first.colour.unwrap_or(BLACK),
            weight: first.weight.unwrap_or(Weight::Regular),
            slant: first.slant.unwrap_or(Slant::Upright),
            underline: first.underline.unwrap_or(Underline::Plain),
            strikethrough: first.strikethrough.unwrap_or(Strikethrough::Plain),
            anchor,
            align,
            inset,
        })
    }
}

/// The ink of a text whose chain names none.
const BLACK: Rgba = Rgba::from_bits(0x0000_00FF);

/// Every field of the look `style` draws, at `scale`.
fn whole_look(style: &RunStyle, scale: f32) -> RunLook {
    RunLook {
        weight: Some(style.weight.unwrap_or(Weight::Regular)),
        slant: Some(style.slant.unwrap_or(Slant::Upright)),
        underline: Some(style.underline.unwrap_or(Underline::Plain)),
        strike: Some(style.strikethrough.unwrap_or(Strikethrough::Plain)),
        ink: Some(style.colour.unwrap_or(BLACK)),
        size: FontSize::new(style.size.unwrap_or(DEFAULT_TEXT_SIZE).get() * scale),
        family: Some(FontFamily::Other(
            style.typeface.clone().unwrap_or_default(),
        )),
    }
}
