//! Document type enumeration.
//!
//! Each Ambre document belongs to one of these four types.
//! The numeric values are stable across serialization (postcard, network).

use crate::error::DocTypeError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Type of an Ambre document.
///
/// The variants are assigned explicit discriminants that are used in binary
/// serialization (postcard) and in the database.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DocType {
    /// Prose - rich-text collaborative editor.
    Prose = 0,
    /// Trame - spreadsheet with formulas and real-time collaboration.
    Trame = 1,
    /// Toile - infinite canvas whiteboard and presentations.
    Toile = 2,
    /// Murmure - end-to-end encrypted messaging channels.
    Murmure = 3,
    /// The settings of one user: a document with one member, opened by no
    /// application (`ambre-spec-user-settings.md`).
    Settings = 4,
}

impl DocType {
    /// Converts a `u8` to a `DocType`, returning `None` if the value is invalid.
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Prose),
            1 => Some(Self::Trame),
            2 => Some(Self::Toile),
            3 => Some(Self::Murmure),
            4 => Some(Self::Settings),
            _ => None,
        }
    }

    /// Returns the `u8` discriminant of this document type.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// The lowercase word the relay stores, the JSON wire carries and a route
    /// path names, which [`DocType::from_str`] reads back.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Prose => "prose",
            Self::Trame => "trame",
            Self::Toile => "toile",
            Self::Murmure => "murmure",
            Self::Settings => "settings",
        }
    }

    /// Returns a human-readable name (English) for the document type.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Prose => "Prose",
            Self::Trame => "Trame",
            Self::Toile => "Toile",
            Self::Murmure => "Murmure",
            Self::Settings => "Settings",
        }
    }

    /// Short monogram glyph for the launcher document card (one badge per type).
    /// ASCII-only (no emoji): the card styles it as a coloured tile. Distinct
    /// across Trame/Toile (both start with "T").
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Prose => "Pr",
            Self::Trame => "Tr",
            Self::Toile => "To",
            Self::Murmure => "Mu",
            Self::Settings => "Se",
        }
    }

    /// Generic, type-describing label for icon-less contexts (browser tab title,
    /// share invitations, future global search). Distinct from the brand
    /// [`Self::name`] ("Trame"): here the document is described generically
    /// ("Spreadsheet") so an unnamed doc reads as "Untitled - Spreadsheet".
    pub const fn generic_label(self) -> &'static str {
        match self {
            Self::Prose => "Document",
            Self::Trame => "Spreadsheet",
            Self::Toile => "Whiteboard",
            Self::Murmure => "Channel",
            Self::Settings => "Settings",
        }
    }

    /// The document types the launcher "new document" picker can create, in
    /// display order (`ambre-spec-launcher.md`, CHROME-038). This is the single
    /// source of truth the app-agnostic type picker iterates -- it never
    /// hardcodes a type.
    ///
    /// Only types whose Logic state can actually be instantiated
    /// (`ambre_logic::DocState::new`) are listed. `Murmure` returns `None`
    /// there (no engine yet), and creating one would yield a document that
    /// never renders.
    pub const fn creatable() -> &'static [DocType] {
        &[Self::Trame, Self::Toile, Self::Prose]
    }

    /// Returns a short description of the document type.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Prose => "Rich-text collaborative editor",
            Self::Trame => "Spreadsheet with formulas and real-time collaboration",
            Self::Toile => "Infinite canvas whiteboard and presentations",
            Self::Murmure => "End-to-end encrypted messaging channels",
            Self::Settings => "The settings of one user",
        }
    }
}

impl fmt::Display for DocType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Parses an owned document type word, as a database row holds it.
impl TryFrom<String> for DocType {
    type Error = DocTypeError;

    fn try_from(word: String) -> Result<Self, Self::Error> {
        word.parse()
    }
}

/// Parses a document type from its lowercase word, exactly as `as_str` writes
/// it. The match is strict, so `"Prose"` is refused and each set holds one
/// spelling.
impl FromStr for DocType {
    type Err = DocTypeError;

    fn from_str(word: &str) -> Result<Self, Self::Err> {
        match word {
            "prose" => Ok(Self::Prose),
            "trame" => Ok(Self::Trame),
            "toile" => Ok(Self::Toile),
            "murmure" => Ok(Self::Murmure),
            "settings" => Ok(Self::Settings),
            _ => Err(DocTypeError::InvalidString(word.to_string())),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "doc_type_tests.rs"]
mod tests;
