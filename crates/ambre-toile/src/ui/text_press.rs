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
use super::style::{Mix, StyleModel};
use super::text_shown::Paragraphs;
use crate::message::{ListKind, TextEdit};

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
    let (font, mixed) = (&model.base.font, &model.mixed);
    let text = model.text.as_ref();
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

/// What a press on the switch of `change` writes. It takes the change off where
/// the whole text holds it, else sets it for all of the text (`TOILE-UI-514`).
#[must_use]
pub fn press(model: &StyleModel, change: &TextEdit) -> TextEdit {
    let on = held(model, change) != Held::All;
    match change {
        TextEdit::Weight(_) => TextEdit::Weight(Weight::from_bool(on)),
        TextEdit::Slant(_) => TextEdit::Slant(Slant::from_bool(on)),
        TextEdit::Underline(_) => TextEdit::Underline(Underline::from_bool(on)),
        TextEdit::Strike(_) => TextEdit::Strike(Strikethrough::from_bool(on)),
        TextEdit::List(kind) => TextEdit::List(kind.filter(|_| on)),
        other => other.clone(),
    }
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
