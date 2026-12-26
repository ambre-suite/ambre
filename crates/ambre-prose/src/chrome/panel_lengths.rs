//! The lengths the fields of the context panel take. A margin or an indent
//! reads in centimetres, or in inches under a locale that measures in US units.
//! The space of a paragraph reads in points, as the size of its font does.
//! Each type tells the field its unit, its step and its floor.

use ambre_chrome::FieldLength as _;
use ambre_core::{Mm, PrintLength, Pt};

use leptos::prelude::*;

use super::ProseSignals;

/// A length of the panel in centimetres: a margin or an indent, stored in
/// millimetres (`PROSE-UI-291`).
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Centimetres(PrintLength<Mm>);

impl Centimetres {
    /// The field length of `length`.
    pub(super) const fn new(length: PrintLength<Mm>) -> Self {
        Self(length)
    }

    /// The length the field holds.
    pub(super) const fn get(self) -> PrintLength<Mm> {
        self.0
    }
}

impl ambre_chrome::FieldLength for Centimetres {
    const UNIT: &'static ambre_chrome::LengthUnit = &ambre_chrome::LengthUnit {
        suffix: "cm",
        step: 0.1,
        floor: Some(0.0),
        scale: 0.1,
    };

    fn to_field(self) -> f64 {
        f64::from(self.0.get())
    }

    fn of_field(value: f64) -> Self {
        Self(PrintLength::<Mm>::narrowed(value))
    }
}

/// An indent of the panel in inches, under a locale that measures in US
/// units (`PROSE-UI-293`). A point is a 72nd of an inch.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Inches(PrintLength<Pt>);

impl Inches {
    /// The field length of `length`.
    pub(super) const fn new(length: PrintLength<Pt>) -> Self {
        Self(length)
    }

    /// The length the field holds.
    pub(super) const fn get(self) -> PrintLength<Pt> {
        self.0
    }
}

impl ambre_chrome::FieldLength for Inches {
    const UNIT: &'static ambre_chrome::LengthUnit = &ambre_chrome::LengthUnit {
        suffix: "in",
        step: 0.1,
        floor: Some(0.0),
        scale: 1.0 / 72.0,
    };

    fn to_field(self) -> f64 {
        f64::from(self.0.get())
    }

    fn of_field(value: f64) -> Self {
        Self(PrintLength::<Pt>::narrowed(value))
    }
}

/// The space above or under a paragraph, in points (`PROSE-UI-668`).
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Points(PrintLength<Pt>);

impl Points {
    /// The field length of `length`.
    pub(super) const fn new(length: PrintLength<Pt>) -> Self {
        Self(length)
    }

    /// The length the field holds.
    pub(super) const fn get(self) -> PrintLength<Pt> {
        self.0
    }
}

impl ambre_chrome::FieldLength for Points {
    const UNIT: &'static ambre_chrome::LengthUnit = &ambre_chrome::LengthUnit {
        suffix: "pt",
        step: 1.0,
        floor: Some(0.0),
        scale: 1.0,
    };

    fn to_field(self) -> f64 {
        f64::from(self.0.get())
    }

    fn of_field(value: f64) -> Self {
        Self(PrintLength::<Pt>::narrowed(value))
    }
}

/// `length` as a field of the panel shows it, with its unit.
pub(super) fn length_text(signals: ProseSignals, length: PrintLength<Pt>) -> String {
    use ambre_client_core::MeasureSystem;
    let (unit, value) = match signals.ruler.with(|ruler| ruler.measure) {
        MeasureSystem::Metric => {
            let shown = Centimetres::new(length.in_unit::<Mm>());
            (Centimetres::UNIT, shown.to_field())
        }
        MeasureSystem::UsCustomary => (Inches::UNIT, Inches::new(length).to_field()),
    };
    format!("{} {}", unit.text(value), unit.suffix)
}
