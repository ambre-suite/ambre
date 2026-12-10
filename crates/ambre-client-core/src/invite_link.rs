//! The fragment of an invite link: the pin of the inviter's signing key, in hexadecimal
//! (`ambre-spec-membership.md section 3`). The launcher writes and reads it, and the Murmure
//! screen that joins a space reads a pasted link with the same codec.
//!
//! A fragment never leaves the browser in a request, so the relay that serves the page never
//! reads the pin off the address.

use ambre_core::{FixedBytes, InviterPin};

/// The field of a link fragment that carries the inviter's pin.
const INVITER_FIELD: &str = "inviter=";

/// The fragment an invite link appends to the path of its page: the pin of the inviter's
/// signing key, in hexadecimal. Inverse of [`inviter_in`].
#[must_use]
pub fn invite_fragment(inviter: &FixedBytes<InviterPin>) -> String {
    format!("#{INVITER_FIELD}{}", inviter.to_hex())
}

/// What the pin field of a fragment holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinField {
    /// The fragment names no pin field.
    Absent,
    /// The field holds no whole pin: its digits stop short, or are no hexadecimal.
    Cut,
    /// The field holds a whole pin.
    Whole(FixedBytes<InviterPin>),
}

/// The pin field of `fragment`, read field by field. The fragment may open on `#` or not, and
/// may carry other fields after an `&`.
#[must_use]
pub fn pin_field(fragment: &str) -> PinField {
    let field = fragment
        .trim_start_matches('#')
        .split('&')
        .find_map(|field| field.strip_prefix(INVITER_FIELD));
    match field {
        None => PinField::Absent,
        Some(hex) => FixedBytes::<InviterPin>::from_hex(hex).map_or(PinField::Cut, PinField::Whole),
    }
}

/// The inviter's pin a link fragment carries, or `None` when the fragment names none or spells
/// no whole pin (`SYNC-209`). A malformed pin pins nothing, and the open then runs as it would
/// with no link.
#[must_use]
pub fn inviter_in(fragment: &str) -> Option<FixedBytes<InviterPin>> {
    match pin_field(fragment) {
        PinField::Whole(pin) => Some(pin),
        PinField::Absent | PinField::Cut => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fragment written reads back its pin. A cut pin and a fragment with no pin field read
    /// apart, and a field after an `&` does not hide the pin.
    #[test]
    fn a_fragment_reads_its_pin_whole_cut_or_absent() {
        let pin = FixedBytes::<InviterPin>::from_hex(&"7a".repeat(32)).expect("a pin");
        let written = invite_fragment(&pin);
        assert_eq!(inviter_in(&written), Some(pin));
        assert_eq!(
            pin_field(&format!("{written}&held=1")),
            PinField::Whole(pin)
        );
        assert_eq!(pin_field(&written[..written.len() - 4]), PinField::Cut);
        assert_eq!(pin_field("#other=1"), PinField::Absent);
        assert_eq!(pin_field(""), PinField::Absent);
    }
}
