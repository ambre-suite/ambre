//! The lengths a part writes: whole English Metric Units, and the text sizes a
//! run may carry.

use super::*;

/// The English Metric Units in one point: 914 400 per inch, 72 points per
/// inch.
pub(super) const EMU_PER_PT: f64 = 12_700.0;

/// One English Metric Unit, the smallest length a part writes.
pub(super) const ONE_EMU: PrintLength<Pt> = PrintLength::<Pt>::new(1.0 / 12_700.0);

/// The text sizes a run may carry: 1 pt to 4 000 pt.
pub(super) const MIN_TEXT_SIZE: PrintLength<Pt> = PrintLength::<Pt>::new(1.0);
pub(super) const MAX_TEXT_SIZE: PrintLength<Pt> = PrintLength::<Pt>::new(4_000.0);

/// A length as a part spells it: whole English Metric Units. A length that
/// is no number reads as zero, and the float cast saturates past the range.
pub(super) fn emu(length: PrintLength<Pt>) -> String {
    let value = (f64::from(length.get()) * EMU_PER_PT).round();
    if value.is_finite() {
        #[expect(clippy::cast_possible_truncation, reason = "the cast saturates")]
        let units = value as i64;
        units.to_string()
    } else {
        "0".to_owned()
    }
}
