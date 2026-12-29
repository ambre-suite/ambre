//! The signs of the money.

use super::list::{NamedSign, named};
use ambre_commands::words;

pub(super) const SIGNS: &[NamedSign] = named![
    '\u{20ac}' => words!(ctxt = "sign", "Euro sign"),
    '\u{a3}' => words!(ctxt = "sign", "Pound sign"),
    '\u{a5}' => words!(ctxt = "sign", "Yen sign"),
    '\u{a2}' => words!(ctxt = "sign", "Cent sign"),
    '\u{a4}' => words!(ctxt = "sign", "Currency sign"),
    '\u{20a3}' => words!(ctxt = "sign", "French franc sign"),
    '\u{20bd}' => words!(ctxt = "sign", "Ruble sign"),
    '\u{20b9}' => words!(ctxt = "sign", "Indian rupee sign"),
    '\u{20a8}' => words!(ctxt = "sign", "Rupee sign"),
    '\u{20ba}' => words!(ctxt = "sign", "Turkish lira sign"),
    '\u{20a4}' => words!(ctxt = "sign", "Lira sign"),
    '\u{20a9}' => words!(ctxt = "sign", "Won sign"),
    '\u{20aa}' => words!(ctxt = "sign", "New shekel sign"),
    '\u{20ab}' => words!(ctxt = "sign", "Dong sign"),
    '\u{20b4}' => words!(ctxt = "sign", "Hryvnia sign"),
    '\u{20b8}' => words!(ctxt = "sign", "Tenge sign"),
    '\u{20b1}' => words!(ctxt = "sign", "Peso sign"),
    '\u{20a6}' => words!(ctxt = "sign", "Naira sign"),
    '\u{20b5}' => words!(ctxt = "sign", "Cedi sign"),
    '\u{20b2}' => words!(ctxt = "sign", "Guarani sign"),
    '\u{20a1}' => words!(ctxt = "sign", "Colon sign"),
    '\u{20ad}' => words!(ctxt = "sign", "Kip sign"),
    '\u{20ae}' => words!(ctxt = "sign", "Tugrik sign"),
    '\u{20a7}' => words!(ctxt = "sign", "Peseta sign"),
    '\u{192}' => words!(ctxt = "sign", "Florin sign"),
];
