//! The lengths the fields of the context panel take. A margin or an indent
//! reads in centimetres, or in inches under a locale that measures in US units.
//! Each type tells the field its unit, its step and its floor.

use ambre_core::{Mm, PrintLength, Pt};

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
