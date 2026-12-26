//! What the view says of the protected ranges, pure for the host tier.

use crate::CellRect;
use crate::ui::data_forms::a1;
use ambre_commands::{tr, trf, trn};
use ambre_core::{Cells, Count, DisplayName, Validated};

/// The refusal of a write in the protected `range`, with the `reason` its
/// `author` gave, and whom to ask: that author, by name once the relay listed
/// the members. `left` counts the cells a batch did not write
/// (`TRAME-FEAT-048`, `TRAME-FEAT-102`).
pub fn refusal(
    range: CellRect,
    left: Count<Cells>,
    author: Option<&Validated<DisplayName>>,
    reason: &str,
) -> String {
    let range = a1(range);
    let stated = if reason.trim().is_empty() {
        trf!("{range} is protected.", range = range)
    } else {
        trf!(
            "{range} is protected: {reason}.",
            range = range,
            reason = sentence(reason)
        )
    };
    let ask = author.map_or_else(
        || tr!("Ask the owner to let you write here.").to_owned(),
        |author| trf!("Ask {name} to let you write here.", name = author.as_str()),
    );
    let refused = format!("{stated} {ask}");
    if left == Count::ZERO {
        return refused;
    }
    let kept = trn!(
        "{count} protected cell kept its value.",
        "{count} protected cells kept their value.",
        left.get()
    );
    format!("{kept} {refused}")
}

/// The word to the others when a collaborator wrote in the protected `range`
/// all the same (`TRAME-FEAT-050`).
pub fn breach(range: CellRect, reason: &str) -> String {
    let range = a1(range);
    if reason.trim().is_empty() {
        trf!(
            "A collaborator wrote in {range}, which is protected.",
            range = range
        )
    } else {
        trf!(
            "A collaborator wrote in {range}, which is protected: {reason}.",
            range = range,
            reason = sentence(reason)
        )
    }
}

/// `reason` without the full stop its author may have typed: the sentence
/// around it ends on its own.
fn sentence(reason: &str) -> &str {
    reason.trim().trim_end_matches('.')
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "protections_tests.rs"]
mod tests;
