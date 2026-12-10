//! Offsets into a text, one family per unit: code points, UTF-8 bytes and
//! UTF-16 code units.
//!
//! One string has three offsets for one place. Loro counts code points, a
//! Rust `String` slices at bytes, and a DOM textarea reports UTF-16 units.
//! A bare integer lets one unit stand for another, and every text past ASCII
//! then lands off by some bytes. One family per unit makes that a type error.
//! The functions below are the only crossings between the units.

use crate::index::{Axis, Len, Pos, Span};

/// The code points of a text. A [`Pos`] of it is the place before the code
/// point it names.
#[derive(PartialEq, Eq)]
pub enum Char {}

impl Axis for Char {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Char");
}

/// The UTF-8 bytes of a text, as a Rust `String` slices it.
#[derive(PartialEq, Eq)]
pub enum Byte {}

impl Axis for Byte {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Byte");
}

/// The UTF-16 code units of a text, as a DOM text field reports them.
#[derive(PartialEq, Eq)]
pub enum Utf16 {}

impl Axis for Utf16 {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Utf16");
}

/// The number of code points in `text`, saturating past `u32::MAX`.
pub fn char_len(text: &str) -> Len<Char> {
    Len::<Char>::of(text.chars().count())
}

/// The `Debug` form of a text a log must not carry: its length alone, spelled
/// `N chars`. Every hand-written redacted `Debug` hands its text here, so each
/// one prints the same spelling, `Variant(N chars)`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RedactedChars(Len<Char>);

impl RedactedChars {
    /// The length of `text`, in code points.
    #[must_use]
    pub fn of(text: &str) -> Self {
        Self(char_len(text))
    }
}

impl std::fmt::Debug for RedactedChars {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} chars", self.0.get())
    }
}

/// The byte where code point `at` of `text` starts. An offset past the last
/// code point gives the end of `text`.
pub fn char_to_byte(text: &str, at: Pos<Char>) -> Pos<Byte> {
    let skip = at.to_index().unwrap_or(usize::MAX);
    Pos::<Byte>::from_usize(
        text.char_indices()
            .nth(skip)
            .map_or(text.len(), |(byte, _)| byte),
    )
}

/// The code-point offset of byte `at` of `text`. A byte inside a code point
/// counts that code point, so it maps past it. A byte past the end gives the
/// number of code points.
pub fn byte_to_char(text: &str, at: Pos<Byte>) -> Pos<Char> {
    let before = text
        .char_indices()
        .take_while(|(byte, _)| *byte < at.to_usize())
        .count();
    Len::<Char>::of(before).as_end()
}

/// The bytes that the code points of `span` cover in `text`.
pub fn char_span_to_bytes(text: &str, span: Span<Char>) -> Span<Byte> {
    Span::<Byte>::new(char_to_byte(text, span.start), char_to_byte(text, span.end))
}

/// The code points that the bytes of `span` cover in `text`, per
/// [`byte_to_char`].
pub fn byte_span_to_chars(text: &str, span: Span<Byte>) -> Span<Char> {
    Span::<Char>::new(byte_to_char(text, span.start), byte_to_char(text, span.end))
}

/// The code-point offset of UTF-16 unit `at` of `text`. A unit between the
/// two halves of a surrogate pair maps before that code point. A unit past
/// the end gives the number of code points.
pub fn utf16_to_char(text: &str, at: Pos<Utf16>) -> Pos<Char> {
    let mut units = 0usize;
    let before = text
        .chars()
        .take_while(|c| {
            units = units.saturating_add(c.len_utf16());
            at.to_index().is_some_and(|at| units <= at)
        })
        .count();
    Len::<Char>::of(before).as_end()
}

/// The UTF-16 offset of code point `at` of `text`. An offset past the last
/// code point gives the UTF-16 length of `text`.
pub fn char_to_utf16(text: &str, at: Pos<Char>) -> Pos<Utf16> {
    let take = at.to_index().unwrap_or(usize::MAX);
    let units: usize = text.chars().take(take).map(char::len_utf16).sum();
    Len::<Utf16>::of(units).as_end()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_offset_tests.rs"]
mod tests;
