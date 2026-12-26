//! The names the reader and the writer share.

use ambre_chart::{ChartLoss, SolidBar};
use ambre_opc::dom::{Element, Ns};

use crate::losses::Losses;

/// The `c:` element `name` under `of`.
pub(super) fn child<'e>(of: &'e Element, name: &str) -> Option<&'e Element> {
    of.child(Ns::C, name)
}

/// The `val` of the `c:` element `name` under `of`.
pub(super) fn value<'e>(of: &'e Element, name: &str) -> Option<&'e str> {
    child(of, name).and_then(|e| e.attr("val"))
}

/// The number the `c:` element `name` holds.
pub(super) fn number<N: std::str::FromStr>(of: &Element, name: &str) -> Option<N> {
    // A strict file ends a percentage with its sign.
    value(of, name)?.trim_end_matches('%').parse().ok()
}

/// The flag the `c:` element `name` holds: `None` when it is absent, and set
/// when it carries no value.
pub(super) fn flag(of: &Element, name: &str) -> Option<bool> {
    child(of, name).map(|e| !matches!(e.attr("val"), Some("0" | "false")))
}

/// Whether the `c:` element `name` stands under `of` and is set.
pub(super) fn is_set(of: &Element, name: &str) -> bool {
    flag(of, name) == Some(true)
}

/// Each solid, under its name in a file.
pub(super) const SOLIDS: [(SolidBar, &str); 6] = [
    (SolidBar::Box, "box"),
    (SolidBar::Cylinder, "cylinder"),
    (SolidBar::Cone, "cone"),
    (SolidBar::ConeToMax, "coneToMax"),
    (SolidBar::Pyramid, "pyramid"),
    (SolidBar::PyramidToMax, "pyramidToMax"),
];

/// `loss`, when `element` holds the `c:` element `name`.
pub(super) fn meet_child(losses: &mut Losses, element: &Element, name: &str, loss: ChartLoss) {
    if child(element, name).is_some() {
        losses.meet(loss);
    }
}
