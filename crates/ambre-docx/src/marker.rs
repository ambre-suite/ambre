//! The marker of a list level and the step it hangs in, which the Word and
//! the OpenDocument codecs share.

use ambre_core::{Bounded, Count, NarrowCount, PrintLength, Pt, bullet_at};
use serde::{Deserialize, Serialize};

use crate::model::{ListDepth, ListKind};

/// The width of one level of a list that names no indent. The text starts one
/// step past the level above, and the marker stands in the step before.
pub const LIST_STEP: PrintLength<Pt> = PrintLength::<Pt>::new(22.0);

/// The levels an item stands under: the marker of its count.
enum ItemLevel {}

impl NarrowCount for ItemLevel {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WordItemLevel");
}

/// Whether the indents of a level are those of a list that names none. That is
/// the step a writer gives it, or the half inch Word gives a new list.
#[must_use]
pub fn is_stepped(
    level: Bounded<ListDepth>,
    left: Option<PrintLength<Pt>>,
    first: Option<PrintLength<Pt>>,
) -> bool {
    let steps = f32::from(level.get()) + 1.0;
    [(LIST_STEP.get(), LIST_STEP.get()), (36.0, 18.0)]
        .iter()
        .any(|(step, hanging)| {
            left == Some(PrintLength::new(step * steps))
                && first == Some(PrintLength::new(-hanging))
        })
}

/// The text a list level draws: the character before its number and the
/// one after, as `(%1)` or `%1-` spell them. A bullet is its one character,
/// in `before`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MarkerText {
    pub before: Option<char>,
    pub after: Option<char>,
}

impl MarkerText {
    /// The marker a Word `w:lvlText` spells for a numbered level: one
    /// placeholder, at most one character on each side. `None` for any
    /// other text, as `%1.%2.`.
    #[must_use]
    pub fn of_numbered(text: &str) -> Option<Self> {
        Self::spelled_numbered(text)
    }

    /// The marker a writer gives a list of `kind` that names none: the
    /// bullet of the level, or a number and a full stop.
    #[must_use]
    pub fn plain(kind: ListKind, level: Bounded<ListDepth>) -> Self {
        match kind {
            ListKind::Bullet => Self {
                before: Some(bullet_at(Count::<ItemLevel>::new(u32::from(level.get())))),
                after: None,
            },
            ListKind::Numbered(_) => Self {
                before: None,
                after: Some('.'),
            },
        }
    }

    /// `marker`, or `None` when it is the plain marker of `kind` at `level`,
    /// which a list of no marker of its own draws.
    #[must_use]
    pub fn own(marker: Option<Self>, kind: ListKind, level: Bounded<ListDepth>) -> Option<Self> {
        marker.filter(|marker| *marker != Self::plain(kind, level))
    }

    fn spelled_numbered(text: &str) -> Option<Self> {
        let mut chars = text.chars().peekable();
        let mut before = None;
        if chars.peek().is_some_and(|c| *c != '%') {
            before = chars.next();
        }
        if chars.next()? != '%' || !chars.next()?.is_ascii_digit() {
            return None;
        }
        let after = chars.next();
        if chars.next().is_some() {
            return None;
        }
        Some(Self { before, after })
    }

    /// The marker a Word `w:lvlText` spells for a bullet level. A symbol
    /// font's private code reads as the bullet it draws.
    #[must_use]
    pub fn of_bullet(text: &str) -> Option<Self> {
        let mut chars = text.chars();
        let glyph = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        let glyph = match u32::from(glyph) {
            0xF0B7 | 0xF06C => '\u{2022}',
            0xF0A7 | 0xF06E => '\u{25AA}',
            0xF0D8 => '\u{27A2}',
            0xF0FC => '\u{2713}',
            0xF076 => '\u{2756}',
            0xF0E0 => '\u{2794}',
            0xF02D | 0xF0BE => '\u{2013}',
            0xF000..=0xF0FF => '\u{2022}',
            _ if glyph == 'o' => '\u{25E6}',
            _ => glyph,
        };
        Some(Self {
            before: Some(glyph),
            after: None,
        })
    }

    /// The Word `w:lvlText` of the marker at level `level`, zero-based.
    #[must_use]
    pub fn level_text(self, kind: ListKind, level: Bounded<ListDepth>) -> String {
        match kind {
            ListKind::Bullet => self.before.unwrap_or('\u{2022}').to_string(),
            ListKind::Numbered(_) => {
                let mut text = String::new();
                text.extend(self.before);
                text.push('%');
                text.push_str(&(level.get() + 1).to_string());
                text.extend(self.after);
                text
            }
        }
    }
}
