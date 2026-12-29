//! What a press on a control of a text writes, and how far a text already
//! holds it. A control is the change it writes, so no control has code of its
//! own.

use ambre_commands::Reading;
use ambre_core::cell::CellVAlign;
use ambre_core::mode::Availability;
use ambre_core::{
    Flag as _, OrderedStyle, Properties, Slant, StaticKey, StepDirection, Strikethrough, TextAlign,
    Underline, Weight,
};

use super::panel;
use super::style::{Mix, MixedFlags, StyleModel};
use super::text_shown::{Paragraphs, StyleFold, TextShown};
use super::walk::TextHost;
use crate::message::{Body, ElementStyle, ListKind, TextEdit};

/// How far a text holds the change a control writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held {
    All,
    Part,
    Nowhere,
}

impl Held {
    /// How far a text holds `wanted`, where a field reads `value` and is `mix`.
    fn of<T: PartialEq>(mix: Mix, value: &T, wanted: &T) -> Self {
        match mix {
            Mix::Mixed => Self::Part,
            Mix::Uniform if value == wanted => Self::All,
            Mix::Uniform => Self::Nowhere,
        }
    }

    /// The same for a field of the paragraphs. A text that is none holds none.
    fn read<T: PartialEq>(reading: Option<&Reading<T>>, wanted: &T) -> Self {
        match reading {
            None => Self::Nowhere,
            Some(Reading::Mixed) => Self::Part,
            Some(Reading::Uniform(value)) => Self::of(Mix::Uniform, value, wanted),
        }
    }
}

/// The changes the control of `id` writes: one for a button, and one per seat
/// for an alignment or a numbering.
#[must_use]
pub fn changes(id: StaticKey<Properties>) -> &'static [TextEdit] {
    const ALL: &[(StaticKey<Properties>, &[TextEdit])] = &[
        (panel::BOLD, &[TextEdit::Weight(Weight::Bold)]),
        (panel::ITALIC, &[TextEdit::Slant(Slant::Italic)]),
        (
            panel::UNDERLINE,
            &[TextEdit::Underline(Underline::Underlined)],
        ),
        (
            panel::STRIKETHROUGH,
            &[TextEdit::Strike(Strikethrough::Struck)],
        ),
        (panel::BULLETS, &[TextEdit::List(Some(ListKind::Bullet))]),
        (
            panel::NUMBERS,
            &[TextEdit::List(Some(ListKind::Ordered(
                OrderedStyle::Decimal,
            )))],
        ),
        (
            panel::NUMBERING,
            &[
                TextEdit::List(Some(ListKind::Ordered(OrderedStyle::Decimal))),
                TextEdit::List(Some(ListKind::Ordered(OrderedStyle::LowerAlpha))),
                TextEdit::List(Some(ListKind::Ordered(OrderedStyle::LowerRoman))),
                TextEdit::List(Some(ListKind::Ordered(OrderedStyle::UpperAlpha))),
                TextEdit::List(Some(ListKind::Ordered(OrderedStyle::UpperRoman))),
            ],
        ),
        (
            panel::LEVEL_OUT,
            &[TextEdit::Level(StepDirection::Backward)],
        ),
        (panel::LEVEL_IN, &[TextEdit::Level(StepDirection::Forward)]),
        (
            panel::ALIGN_TEXT,
            &[
                TextEdit::Align(TextAlign::Left),
                TextEdit::Align(TextAlign::Center),
                TextEdit::Align(TextAlign::Right),
                TextEdit::Align(TextAlign::Justify),
            ],
        ),
        (
            panel::PLACE_TEXT,
            &[
                TextEdit::Place(CellVAlign::Top),
                TextEdit::Place(CellVAlign::Middle),
                TextEdit::Place(CellVAlign::Bottom),
            ],
        ),
    ];
    ALL.iter()
        .find(|(of, _)| *of == id)
        .map_or(&[], |(_, changes)| changes)
}

/// How far the text of `model` holds `change`. A list of numbers of any style
/// holds the one of the button.
#[must_use]
pub fn held(model: &StyleModel, change: &TextEdit) -> Held {
    held_in(&model.base, &model.mixed, model.text.as_ref(), change)
}

/// The same, for letters that draw in `base` where `mixed` raises no flag, in
/// paragraphs that show `text`.
fn held_in(
    base: &ElementStyle,
    mixed: &MixedFlags,
    text: Option<&TextShown>,
    change: &TextEdit,
) -> Held {
    let font = &base.font;
    match change {
        TextEdit::Weight(on) => Held::of(mixed.bold, &Weight::from_bool(font.weight.is_bold()), on),
        TextEdit::Slant(on) => Held::of(mixed.italic, &font.italic, on),
        TextEdit::Underline(on) => Held::of(mixed.underline, &font.underline, on),
        TextEdit::Strike(on) => Held::of(mixed.strikethrough, &font.strikethrough, on),
        TextEdit::Align(side) => Held::read(text.map(|t| &t.align), side),
        TextEdit::Place(height) => Held::read(text.map(|t| &t.place), height),
        TextEdit::List(kind) => {
            let family = |kind: &Option<ListKind>| kind.as_ref().map(std::mem::discriminant);
            let shown = text.map(|t| match &t.list {
                Reading::Mixed => Reading::Mixed,
                Reading::Uniform(kind) => Reading::Uniform(family(kind)),
            });
            Held::read(shown.as_ref(), &family(kind))
        }
        TextEdit::Ink(_) | TextEdit::Size(_) | TextEdit::Family(_) | TextEdit::Level(_) => {
            Held::Nowhere
        }
    }
}

/// How far the text of `model` holds the seat `change` of a row. A seat of the
/// numbers holds its own style alone (`TOILE-UI-580`).
#[must_use]
pub fn seated(model: &StyleModel, change: &TextEdit) -> Held {
    match change {
        TextEdit::List(kind) => Held::read(model.text.as_ref().map(|t| &t.list), kind),
        other => held(model, other),
    }
}

/// What a press on the switch of `change` writes where the text holds it so
/// far. It takes the change off where the whole text holds it, else sets it
/// for all of the text (`TOILE-UI-514`).
fn press(held: Held, change: &TextEdit) -> TextEdit {
    let on = held != Held::All;
    match change {
        TextEdit::Weight(_) => TextEdit::Weight(Weight::from_bool(on)),
        TextEdit::Slant(_) => TextEdit::Slant(Slant::from_bool(on)),
        TextEdit::Underline(_) => TextEdit::Underline(Underline::from_bool(on)),
        TextEdit::Strike(_) => TextEdit::Strike(Strikethrough::from_bool(on)),
        TextEdit::List(kind) => TextEdit::List(kind.filter(|_| on)),
        other => other.clone(),
    }
}

/// The same, over the letters `fold` holds, in paragraphs that show `text`.
/// Whoever holds the text asks, never the page: the look it shows can be
/// older than the last press (`TOILE-UI-608`).
pub(super) fn press_over(
    fold: &StyleFold,
    text: Option<&TextShown>,
    change: &TextEdit,
) -> TextEdit {
    let held = fold.base.as_ref().map_or(Held::Nowhere, |base| {
        held_in(base, &fold.mixed, text, change)
    });
    press(held, change)
}

/// The same, over whole texts: the host, the style and the body of each.
pub(crate) fn press_on(texts: &[(TextHost, ElementStyle, Body)], change: &TextEdit) -> TextEdit {
    let mut fold = StyleFold::default();
    for (_, style, body) in texts {
        fold.add_body(style, Some(body));
    }
    let shown = texts
        .iter()
        .map(|(host, style, body)| TextShown::of(*host, style, body))
        .reduce(TextShown::joined);
    press_over(&fold, shown.as_ref(), change)
}

/// Whether a press on `change` can act. A level asks for a list, and a list
/// for a paragraph (`TOILE-UI-515`). An editor open on an empty text holds one.
#[must_use]
pub fn availability(model: &StyleModel, change: &TextEdit) -> Availability {
    let text = model.text.as_ref();
    let acts = match change {
        TextEdit::Level(_) => text.is_some_and(|text| text.list != Reading::Uniform(None)),
        TextEdit::List(_) => {
            text.is_some_and(|text| text.paragraphs == Paragraphs::Some || text.letters.is_some())
        }
        _ => true,
    };
    if acts {
        Availability::Enabled
    } else {
        Availability::Disabled
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_press_tests.rs"]
mod tests;
