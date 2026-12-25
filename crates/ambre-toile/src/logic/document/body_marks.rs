//! The looks of a body, as marks on its letters (`TOILE-327`).
//!
//! One key per field, so two peers who set two fields of one run keep both.
//! A mark on a run grows with what is typed at its end, as a person expects
//! of bold. A mark on a paragraph covers the paragraph and its closing break,
//! and grows at its start. The look of a paragraph is the one its first
//! letter carries. An unset field is a cleared mark, never a value.

use ambre_core::crdt::CrdtName as _;
use ambre_core::index::{Pos, Span};
use ambre_core::{
    Bounded, Char, Flag as _, FontFamily, FontSize, OrderedStyle, Rgba, Slant, Strikethrough,
    TextAlign, Underline, Weight, char_len,
};
use loro::{
    ExpandType, LoroDoc, LoroResult, LoroText, LoroValue, StyleConfig, StyleConfigMap, TextDelta,
};

use crate::message::{
    Body, ListItem, ListKind, ListLevel, ParagraphLook, Run, RunLook, TEXT_FONT_SIZE_MAX,
};

ambre_core::crdt_names! {
    /// The keys of the marks on the body of an element.
    pub(crate) enum MarkKey {
        /// Whether the run draws in the bold face.
        Bold = "b",
        /// Whether the run draws in the italic face.
        Italic = "i",
        /// Whether a line runs under the run.
        Underline = "u",
        /// Whether a line runs through the run.
        Strike = "s",
        /// The colour of the run, as its RGBA bits.
        Ink = "fg",
        /// The size of the run, in points.
        Size = "fs",
        /// The label of the family of the run.
        Family = "ff",
        /// The code of the alignment of the paragraph.
        Align = "al",
        /// The list the paragraph is an item of: nine times its kind, plus
        /// its level. Kind zero is a bullet, and an ordinal style is its code
        /// plus one.
        List = "li",
    }
}

impl MarkKey {
    /// The keys a run carries.
    const RUN: [Self; 7] = [
        Self::Bold,
        Self::Italic,
        Self::Underline,
        Self::Strike,
        Self::Ink,
        Self::Size,
        Self::Family,
    ];
    /// The keys a paragraph carries.
    const PARAGRAPH: [Self; 2] = [Self::Align, Self::List];

    /// What the mark does to a letter typed at its edge.
    fn expand(self) -> ExpandType {
        if Self::PARAGRAPH.contains(&self) {
            ExpandType::Before
        } else {
            ExpandType::After
        }
    }
}

/// Teach a board the marks a body carries. The engine calls it once, when it
/// takes the document, before any mark is written.
pub(crate) fn configure(doc: &LoroDoc) {
    let mut styles = StyleConfigMap::new();
    for &key in MarkKey::ALL {
        styles.insert(
            key.as_str().into(),
            StyleConfig {
                expand: key.expand(),
            },
        );
    }
    doc.config_text_style(styles);
}

/// The value the document holds for field `key` of a run, `None` for a field
/// the run does not set.
fn run_value(look: &RunLook, key: MarkKey) -> Option<LoroValue> {
    Some(match key {
        MarkKey::Bold => look.weight?.as_bool().into(),
        MarkKey::Italic => look.slant?.as_bool().into(),
        MarkKey::Underline => look.underline?.as_bool().into(),
        MarkKey::Strike => look.strike?.as_bool().into(),
        MarkKey::Ink => i64::from(look.ink?.bits()).into(),
        MarkKey::Size => f64::from(look.size?.points()).into(),
        MarkKey::Family => look.family.as_ref()?.label().into(),
        MarkKey::Align | MarkKey::List => return None,
    })
}

/// [`run_value`], for a field of a paragraph.
fn paragraph_value(look: ParagraphLook, key: MarkKey) -> Option<LoroValue> {
    let code = match key {
        MarkKey::Align => i64::from(look.align?.code()),
        MarkKey::List => {
            let item = look.list?;
            let kind = match item.kind {
                ListKind::Bullet => 0,
                ListKind::Ordered(style) => i64::from(style.code()) + 1,
            };
            kind * LEVELS + i64::from(item.level.get())
        }
        _ => return None,
    };
    Some(code.into())
}

/// How many levels a list has.
const LEVELS: i64 = Bounded::<ListLevel>::MAX.get() as i64 + 1;

/// The item a stored list code names. A code no build writes names none.
fn list_item(code: i64) -> Option<ListItem> {
    let level = u8::try_from(code.checked_rem_euclid(LEVELS)?).ok()?;
    let kind = u8::try_from(code.checked_div_euclid(LEVELS)?).ok()?;
    Some(ListItem {
        kind: match kind.checked_sub(1) {
            None => ListKind::Bullet,
            Some(style) => ListKind::Ordered(OrderedStyle::from_code(style)?),
        },
        level: Bounded::<ListLevel>::new(level)?,
    })
}

/// Read one mark into the look it sets. A peer writes the value, so one this
/// build does not read sets nothing, and a size past the cap reads as the
/// cap (`CANVAS-088`).
fn take(run: &mut RunLook, paragraph: &mut ParagraphLook, key: &str, value: &LoroValue) {
    let Some(key) = MarkKey::parse(key) else {
        return;
    };
    match (key, value) {
        (MarkKey::Bold, LoroValue::Bool(on)) => run.weight = Some(Weight::from_bool(*on)),
        (MarkKey::Italic, LoroValue::Bool(on)) => run.slant = Some(Slant::from_bool(*on)),
        (MarkKey::Underline, LoroValue::Bool(on)) => {
            run.underline = Some(Underline::from_bool(*on));
        }
        (MarkKey::Strike, LoroValue::Bool(on)) => {
            run.strike = Some(Strikethrough::from_bool(*on));
        }
        (MarkKey::Ink, LoroValue::I64(bits)) => {
            run.ink = u32::try_from(*bits).ok().map(Rgba::from_bits);
        }
        (MarkKey::Size, LoroValue::Double(points)) => {
            run.size = FontSize::try_from(*points as f32)
                .ok()
                .filter(|size| size.points() > 0.0)
                .map(|size| size.at_most(TEXT_FONT_SIZE_MAX));
        }
        (MarkKey::Family, LoroValue::String(label)) => {
            run.family = Some(FontFamily::from_label(label));
        }
        (MarkKey::Align, LoroValue::I64(code)) => {
            paragraph.align = u8::try_from(*code).ok().and_then(TextAlign::from_code);
        }
        (MarkKey::List, LoroValue::I64(code)) => paragraph.list = list_item(*code),
        _ => {}
    }
}

/// The body `text` holds.
pub(crate) fn read(text: &LoroText) -> Body {
    let mut letters = String::with_capacity(text.len_utf8());
    let mut runs = Vec::new();
    let mut paragraphs = Vec::new();
    // Whether the next letter opens a paragraph.
    let mut opens = true;
    for piece in text.to_delta() {
        let TextDelta::Insert { insert, attributes } = piece else {
            continue;
        };
        let (mut run, mut paragraph) = (RunLook::default(), ParagraphLook::default());
        for (key, value) in attributes.iter().flatten() {
            take(&mut run, &mut paragraph, key, value);
        }
        for line in insert.split_inclusive('\n') {
            if opens {
                paragraphs.push(paragraph);
            }
            opens = line.ends_with('\n');
        }
        runs.push(Run {
            len: char_len(&insert),
            look: run,
        });
        letters.push_str(&insert);
    }
    Body::from_parts(letters, runs, paragraphs)
}

/// Bring the marks of `text` to the looks of `target`, whose letters it
/// holds. Only a field that reads otherwise is written, so a peer's change
/// to another field or to another run is left alone.
///
/// # Errors
///
/// The first mark the text refuses.
pub(crate) fn write(text: &LoroText, target: &Body) -> LoroResult<()> {
    let held = read(text);
    if held == *target {
        return Ok(());
    }
    let end = char_len(target.text()).as_end();
    // The runs of both bodies cut the letters into spans of one look each.
    let mut cuts = Vec::new();
    let mut at = Pos::<Char>::ZERO;
    while at < end {
        let (old, old_end) = held.run_at(at);
        let (new, new_end) = target.run_at(at);
        let to = [old_end, new_end].into_iter().flatten().fold(end, Pos::min);
        cuts.push((Span::new(at, to), old, new));
        at = to;
    }
    for key in MarkKey::RUN {
        let changes = cuts
            .iter()
            .map(|(span, old, new)| (*span, run_value(old, key), run_value(new, key)));
        write_field(text, key, changes)?;
    }
    let looks = || {
        held.paragraphs()
            .zip(target.paragraphs())
            .map(|((span, _, old), (_, _, new))| {
                (Span::new(span.start, span.end.next().min(end)), old, new)
            })
            .filter(|(span, _, _)| !span.is_empty())
    };
    for key in MarkKey::PARAGRAPH {
        let changes = looks()
            .map(|(span, old, new)| (span, paragraph_value(old, key), paragraph_value(new, key)));
        write_field(text, key, changes)?;
    }
    Ok(())
}

/// Write field `key` over each span whose old value is not its new one.
/// Neighbours that take one value share one mark.
fn write_field(
    text: &LoroText,
    key: MarkKey,
    changes: impl Iterator<Item = (Span<Char>, Option<LoroValue>, Option<LoroValue>)>,
) -> LoroResult<()> {
    let mut open: Option<(Span<Char>, Option<LoroValue>)> = None;
    let put = |(span, value): (Span<Char>, Option<LoroValue>)| match value {
        Some(value) => text.mark(span.to_usize_range(), key.as_str(), value),
        None => text.unmark(span.to_usize_range(), key.as_str()),
    };
    for (span, _, new) in changes.filter(|(_, old, new)| old != new) {
        match &mut open {
            Some((held, value)) if held.end == span.start && *value == new => held.end = span.end,
            _ => {
                if let Some(done) = open.replace((span, new)) {
                    put(done)?;
                }
            }
        }
    }
    open.map_or(Ok(()), put)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "body_marks_tests.rs"]
mod tests;
