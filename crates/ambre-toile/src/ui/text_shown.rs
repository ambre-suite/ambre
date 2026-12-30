//! What the controls of a text show, for the texts of a selection and for the
//! letters selected under edit (`TOILE-UI-513`).

use std::borrow::Cow;

use ambre_commands::Reading;
use ambre_core::cell::CellVAlign;
use ambre_core::index::Len;
use ambre_core::{Bounded, Char, FontWeight, TextAlign};

use super::style::MixedFlags;
use super::walk::TextHost;
use crate::message::{Body, ElementStyle, FontSizeChoice, ListKind, RunLook};

/// Whether a text holds a paragraph a list can take.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paragraphs {
    /// A text never written holds none.
    None,
    /// One at least.
    Some,
}

/// What a selection reads of its paragraphs and of its place, beside the
/// style of its letters.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TextShown {
    /// The alignment the paragraphs are drawn with.
    pub align: Reading<TextAlign>,
    /// Where the text stands in the height of its element.
    pub place: Reading<CellVAlign>,
    /// The list the paragraphs are in, `None` for plain ones.
    pub list: Reading<Option<ListKind>>,
    /// Whether there is a paragraph to put in a list.
    pub paragraphs: Paragraphs,
    /// The letters selected in the text under edit, zero for a caret. `None`
    /// when no text is under edit.
    pub letters: Option<Len<Char>>,
}

/// The value of both, mixed when they differ.
fn agree<T: PartialEq>(a: Reading<T>, b: Reading<T>) -> Reading<T> {
    if a == b { a } else { Reading::Mixed }
}

impl TextShown {
    /// What `body` shows in an element of `host` and `style`. A paragraph
    /// with no letter counts only when it is the first one.
    pub(super) fn of(host: TextHost, style: &ElementStyle, body: &Body) -> Self {
        let (side, height) = host.seat();
        let place = Reading::Uniform(style.place.unwrap_or(height));
        body.paragraphs()
            .enumerate()
            .filter(|(index, (_, letters, _))| *index == 0 || !letters.is_empty())
            .map(|(_, (_, _, look))| Self {
                align: Reading::Uniform(look.align.or(style.align).unwrap_or(side)),
                place,
                list: Reading::Uniform(look.list.map(|item| item.kind)),
                paragraphs: Paragraphs::Some,
                letters: None,
            })
            .reduce(Self::joined)
            .unwrap_or(Self {
                align: Reading::Uniform(side),
                place,
                list: Reading::Uniform(None),
                paragraphs: Paragraphs::None,
                letters: None,
            })
    }

    /// The line under the title of the panel while letters are selected
    /// under edit: how many.
    #[must_use]
    pub fn selected(&self) -> Option<String> {
        let count = self.letters?.to_usize();
        (count > 0).then(|| {
            ambre_commands::trn!(
                "{count} character selected",
                "{count} characters selected",
                count
            )
        })
    }

    /// What two texts show together.
    pub(super) fn joined(self, other: Self) -> Self {
        Self {
            align: agree(self.align, other.align),
            place: agree(self.place, other.place),
            list: agree(self.list, other.list),
            paragraphs: match (self.paragraphs, other.paragraphs) {
                (Paragraphs::None, Paragraphs::None) => Paragraphs::None,
                _ => Paragraphs::Some,
            },
            letters: self.letters,
        }
    }
}

/// The style a run draws in: the one of its element, and what it sets over it.
fn dressed(style: &ElementStyle, look: &RunLook) -> ElementStyle {
    let mut style = style.clone();
    if let Some(weight) = look.weight {
        style.font.weight = Bounded::<FontWeight>::of(weight);
    }
    if let Some(slant) = look.slant {
        style.font.italic = slant;
    }
    if let Some(line) = look.underline {
        style.font.underline = line;
    }
    if let Some(line) = look.strike {
        style.font.strikethrough = line;
    }
    if look.ink.is_some() {
        style.text_color = look.ink;
    }
    if look.size.is_some() {
        style.font.size = FontSizeChoice::picked(look.size);
    }
    if look.family.is_some() {
        style.font.family.clone_from(&look.family);
    }
    style
}

/// The styles of a selection, folded into the first one and the fields in
/// which another differs.
#[derive(Default)]
pub(super) struct StyleFold {
    pub(super) base: Option<ElementStyle>,
    pub(super) mixed: MixedFlags,
}

impl StyleFold {
    /// Fold in one style.
    pub(super) fn add(&mut self, style: Cow<'_, ElementStyle>) {
        match &self.base {
            Some(base) => self.mixed.differ(base, &style),
            None => self.base = Some(style.into_owned()),
        }
    }

    /// Fold in one run of an element of `style`.
    pub(super) fn add_run(&mut self, style: &ElementStyle, look: &RunLook) {
        self.add(Cow::Owned(dressed(style, look)));
    }

    /// Fold in an element of `style` with the runs of its `body`.
    pub(super) fn add_body(&mut self, style: &ElementStyle, body: Option<&Body>) {
        match body.filter(|body| body.runs().next().is_some()) {
            Some(body) => {
                for line in body.lines() {
                    for (_, look) in line.pieces {
                        self.add_run(style, look);
                    }
                }
                // Empty lines alone hold no run to fold in.
                if self.base.is_none() {
                    self.add(Cow::Borrowed(style));
                }
            }
            None => self.add(Cow::Borrowed(style)),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_shown_tests.rs"]
mod tests;
