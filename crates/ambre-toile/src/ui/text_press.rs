//! What a press on a control of a text writes, and how far a text already
//! holds it. A control is the change it writes, so no control has code of its
//! own.

use ambre_commands::Reading;
use ambre_core::cell::CellVAlign;
use ambre_core::mode::Availability;
use ambre_core::{
    Bounded, Flag as _, FontWeight, Properties, Slant, StaticKey, StepDirection, Strikethrough,
    TextAlign, Underline, Weight,
};

use super::panel;
use super::style::{Mix, StyleModel};
use crate::message::{ListKind, TextEdit};

/// How far a text holds the change a control writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held {
    All,
    Part,
    Nowhere,
}

impl Held {
    fn of(mix: Mix, same: bool) -> Self {
        match (mix, same) {
            (Mix::Mixed, _) => Self::Part,
            (Mix::Uniform, true) => Self::All,
            (Mix::Uniform, false) => Self::Nowhere,
        }
    }

    fn reading<T>(reading: &Reading<T>, same: impl FnOnce(&T) -> bool) -> Self {
        match reading {
            Reading::Mixed => Self::Part,
            Reading::Uniform(value) => Self::of(Mix::Uniform, same(value)),
        }
    }
}

/// The changes the control of `id` writes: one for a button, and one per seat
/// for an alignment.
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
                ambre_core::OrderedStyle::Decimal,
            )))],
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
        TextEdit::Weight(on) => Held::of(
            mixed.bold,
            font.weight.is_bold() == Bounded::<FontWeight>::of(*on).is_bold(),
        ),
        TextEdit::Slant(on) => Held::of(mixed.italic, font.italic == *on),
        TextEdit::Underline(on) => Held::of(mixed.underline, font.underline == *on),
        TextEdit::Strike(on) => Held::of(mixed.strikethrough, font.strikethrough == *on),
        TextEdit::Align(side) => text.map_or(Held::Nowhere, |t| {
            Held::reading(&t.align, |held| held == side)
        }),
        TextEdit::Place(height) => text.map_or(Held::Nowhere, |t| {
            Held::reading(&t.place, |held| held == height)
        }),
        TextEdit::List(kind) => text.map_or(Held::Nowhere, |t| {
            Held::reading(&t.list, |held| {
                held.as_ref().map(std::mem::discriminant)
                    == kind.as_ref().map(std::mem::discriminant)
            })
        }),
        TextEdit::Ink(_) | TextEdit::Size(_) | TextEdit::Family(_) | TextEdit::Level(_) => {
            Held::Nowhere
        }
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

/// Whether a press on `change` can act. A level asks for a list
/// (`TOILE-UI-515`).
#[must_use]
pub fn availability(model: &StyleModel, change: &TextEdit) -> Availability {
    let plain = model
        .text
        .as_ref()
        .is_none_or(|text| text.list == Reading::Uniform(None));
    if plain && matches!(change, TextEdit::Level(_)) {
        Availability::Disabled
    } else {
        Availability::Enabled
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_press_tests.rs"]
mod tests;
