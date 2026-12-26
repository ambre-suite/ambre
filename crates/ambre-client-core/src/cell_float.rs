//! The number a cell holds and a chart draws.

use ambre_core::{Bounds, Refusal};

/// A number a cell holds, as it crosses a public struct or the bus:
/// `Bounded<CellFloat>`, always finite. A chart draws the same number. The formula engine computes in
/// `f64`, and a NaN or an infinity it yields, or a literal it parses, is no
/// cell number (`trame-status-bar`).
///
/// The bounds are the lowest and the highest finite `f64`. `Bounded::new`
/// refuses a NaN, which compares false with both, and each infinity, which
/// lies past one. So the bounds check is the finite check. `Debug` keeps the
/// name of the hand-written `CellNumber`, and a refusal keeps its message.
pub enum CellFloat {}

impl Bounds for CellFloat {
    type Repr = f64;
    const MIN: f64 = f64::MIN;
    const MAX: f64 = f64::MAX;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CellNumber");
    const REFUSAL: Refusal = Refusal::new("", " is not a finite number");
}
