//! The four ways to make one shape of several (`TOILE-FEAT-018`): what each
//! entry sends, and when one can act. The bar, the panel, the menu, the palette
//! and the phone sheet read it.

use ambre_core::id::{Element, Id};
use ambre_core::{Commands, Flag as _, StaticKey};

use crate::logic::boolean::is_closed;
use crate::message::{BoolOp, DisplayElement, DisplayGeom, LockState, Sources, ToileCommand};

/// Make one shape of all of them.
pub const UNITE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.combine.unite");
/// Keep what they all cover.
pub const INTERSECT: StaticKey<Commands> = StaticKey::<Commands>::new("toile.combine.intersect");
/// Cut the bottom one by the others.
pub const SUBTRACT: StaticKey<Commands> = StaticKey::<Commands>::new("toile.combine.subtract");
/// Drop the parts that two of them share.
pub const EXCLUDE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.combine.exclude");

/// The four, in the order each surface shows them.
pub const ALL: [StaticKey<Commands>; 4] = [UNITE, INTERSECT, SUBTRACT, EXCLUDE];

ambre_core::define_flag! {
    /// Whether a selection holds two shapes to combine or more.
    pub enum Combinable {
        No,
        Yes,
    }
}

impl Combinable {
    /// Whether the elements of `selection`, whose data is `selected`, hold two
    /// unlocked shapes with a closed outline (`TOILE-UI-573`).
    #[must_use]
    pub fn of(selection: &[Id<Element>], selected: &[DisplayElement]) -> Self {
        let shapes = selected
            .iter()
            .filter(|e| selection.contains(&e.id) && combines(e));
        Self::from_bool(shapes.count() > 1)
    }
}

/// Whether a combination takes `element`. A line, an open path, a note and a
/// picture bound no outline to combine.
fn combines(element: &DisplayElement) -> bool {
    let closed = match &element.geom {
        DisplayGeom::Rect(_)
        | DisplayGeom::Ellipse(_)
        | DisplayGeom::Triangle(_)
        | DisplayGeom::Flow(..) => true,
        DisplayGeom::Path(path) => is_closed(path),
        _ => false,
    };
    closed && element.locked == LockState::Unlocked
}

/// What the entry of `id` sends for `selection`. `None` when `id` is no
/// combination, and no command when the selection does not hold two shapes.
#[must_use]
pub fn command_for(
    id: StaticKey<Commands>,
    selection: &[Id<Element>],
    selected: &[DisplayElement],
) -> Option<Vec<ToileCommand>> {
    let op = match id {
        UNITE => BoolOp::Union,
        INTERSECT => BoolOp::Intersect,
        SUBTRACT => BoolOp::Subtract,
        EXCLUDE => BoolOp::Exclude,
        _ => return None,
    };
    let combine = || ToileCommand::BooleanOp {
        op,
        ids: selection.to_vec(),
        sources: Sources::Consume,
        correlate: None,
    };
    let holds = Combinable::of(selection, selected);
    Some(
        (holds == Combinable::Yes)
            .then(combine)
            .into_iter()
            .collect(),
    )
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "combine_tests.rs"]
mod tests;
