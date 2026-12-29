//! What helps a user type a formula: the functions that complete a name, then
//! the arguments of the one being called (`trame-cell-editing`).
//!
//! Pure, and read on the UI thread alone, so the list follows the keys
//! (`TRAME-UI-170`). The grid and the formula bar read the same functions.

use ambre_core::index::{Axis, Circular, Pos, Span};
use ambre_core::text_offset::Byte;
use ambre_xlsx::formula::{Argument, open_call, reference_place};

use ambre_core::Flag as _;

use crate::ui::functions::{FUNCTIONS, Function, function_named};

/// The functions of one list, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {}

impl Axis for Offer {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Offer");
}

/// The choice goes around the ends of a list.
impl Circular for Offer {}

/// How many functions a list offers at most (`TRAME-UI-371`).
const OFFERS_MAX: usize = 6;

/// The functions a list offers, the best first.
pub type Offers = [Option<&'static Function>; OFFERS_MAX];

/// What the chrome shows under an open formula.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FormulaHelp {
    /// Nothing to help with.
    #[default]
    Nothing,
    /// `Escape` closed the list, until the name changes.
    Dismissed,
    /// The functions that complete the name at the caret, and the place of
    /// the one `Tab` takes.
    Offers { offers: Offers, chosen: Pos<Offer> },
    /// The caret stands in a call, on this argument of it.
    Call {
        function: &'static Function,
        argument: Pos<Argument>,
    },
}

/// What the edit session of the grid holds, as the chrome shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiveEdit {
    /// No cell is edited.
    #[default]
    Closed,
    /// A cell is edited, and its text is no formula.
    Text,
    /// A formula is edited: its references take their colours, and this helps
    /// with it.
    Formula(FormulaHelp),
}

impl LiveEdit {
    /// Whether a formula is edited.
    #[must_use]
    pub const fn is_formula(self) -> bool {
        matches!(self, Self::Formula(_))
    }
}

/// The function at `place` of a list.
#[must_use]
pub fn offer_at(offers: &Offers, place: Pos<Offer>) -> Option<&'static Function> {
    offers.get(place.to_usize()).copied().flatten()
}

/// The name of a function being typed: the bytes from its first letter to the
/// caret. `None` where no function may start, and inside a word.
#[must_use]
pub fn typed_name(formula: &str, caret: Pos<Byte>) -> Option<Span<Byte>> {
    let before = formula.get(..caret.to_usize())?;
    let is_name = |c: char| c.is_ascii_alphanumeric();
    let start = before.trim_end_matches(is_name).len();
    let name = before.get(start..)?;
    let span = Span::new(Pos::<Byte>::from_usize(start), caret);
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    // The parenthesis of a call already typed follows its name.
    let after = formula.get(caret.to_usize()..)?;
    let after = after.strip_prefix('(').map_or(after, |_| "");
    let read = format!("{before}{after}");
    reference_place(&read, span)
}

/// The functions whose name starts with the one typed before `caret`, at most
/// [`OFFERS_MAX`]. A name typed whole stands first.
#[must_use]
pub fn offers_at(formula: &str, caret: Pos<Byte>) -> Option<Offers> {
    let name = formula.get(typed_name(formula, caret)?.to_usize_range())?;
    let starts = |f: &&Function| {
        f.name
            .get(..name.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(name))
    };
    let whole = |f: &&Function| f.name.len() == name.len();
    let mut found = FUNCTIONS
        .iter()
        .filter(|f| starts(f) && whole(f))
        .chain(FUNCTIONS.iter().filter(|f| starts(f) && !whole(f)));
    let offers: Offers = std::array::from_fn(|_| found.next());
    offers[0].is_some().then_some(offers)
}

/// The call around `caret`, for a function the engine answers.
#[must_use]
pub fn call_at(formula: &str, caret: Pos<Byte>) -> Option<(&'static Function, Pos<Argument>)> {
    let (name, argument) = open_call(formula, caret)?;
    Some((function_named(name)?, argument))
}

/// Take `function` for the name typed before `caret`: the bytes to replace,
/// and the text that replaces them. The caret then stands after its
/// parenthesis, and a parenthesis already there is not doubled.
#[must_use]
pub fn taking(
    formula: &str,
    caret: Pos<Byte>,
    function: &Function,
) -> Option<(Span<Byte>, String)> {
    let mut span = typed_name(formula, caret)?;
    if formula.get(caret.to_usize()..)?.starts_with('(') {
        span.end = span.end.next();
    }
    Some((span, format!("{}(", function.name)))
}

ambre_core::define_flag! {
    /// Whether the caret stands on an argument.
    pub enum AtCaret {
        /// It stands on another one, or past the last.
        Away,
        /// It stands on this one.
        Here,
    }
}

/// The arguments of a function in their order, each with whether the caret
/// stands on it. The last one repeats when it reads `...`.
#[must_use]
pub fn arguments(args: &str, at: Pos<Argument>) -> Vec<(String, AtCaret)> {
    let parts: Vec<&str> = args.split(", ").filter(|part| !part.is_empty()).collect();
    let at = at.to_usize();
    let on = if parts.last() == Some(&"...") {
        at.min(parts.len().saturating_sub(1))
    } else {
        at
    };
    parts
        .into_iter()
        .enumerate()
        .map(|(nth, part)| (part.to_owned(), AtCaret::from_bool(nth == on)))
        .collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "completion_tests.rs"]
mod tests;
