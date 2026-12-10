//! The values the unit tests of the engine and its views build their cases
//! from.

/// The name `text` is, for a test that names a channel, a space or a
/// category within the cap.
pub(crate) fn fit_name(text: &str) -> ambre_core::Validated<ambre_core::Name> {
    ambre_core::Validated::<ambre_core::Name>::parse(text).expect("a name within the cap")
}
