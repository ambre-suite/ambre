//! The names a command carries: a defined name and a sheet name, with the
//! rules each one holds.

use ambre_core::id::Id;
use ambre_core::id::Sheet;
use ambre_core::index::Len;
use ambre_core::{Redacted, RedactedChars, Rule, Validated};

use crate::message::CellRect;

/// A text refused as a defined name: empty, or not a letter or underscore
/// followed by letters, digits and underscores. `Debug` prints the length
/// alone; `Display` quotes the text, for the author who typed it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "{:?} is not a name: a letter or underscore, then letters, digits and underscores",
    .0.as_str()
)]
pub struct InvalidDefinedName(Redacted<String>);

impl InvalidDefinedName {
    /// Wraps a raw value. The constructor checks nothing.
    pub const fn new(value: String) -> Self {
        Self(Redacted::new(value))
    }

    /// Returns the raw text.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// The rule of the name of a workbook named range, as a formula writes it
/// (`TOTAL`), case kept (`trame-named-ranges`). It is an ASCII letter or
/// underscore, then ASCII letters, digits and underscores, which is the shape
/// of a formula bareword. A `Validated<DefinedName>` holds one. The grammar
/// reads some such words as something else first, a cell reference (`A1`) or
/// a boolean (`TRUE`). `DefineName` refuses those. `Debug` prints the length
/// alone, so a log carries none of the name.
pub enum DefinedName {}

impl Rule for DefinedName {
    type Error = InvalidDefinedName;

    fn admit(text: String) -> Result<String, InvalidDefinedName> {
        let mut chars = text.chars();
        let starts = chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
        if starts && chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            Ok(text)
        } else {
            Err(InvalidDefinedName(Redacted::new(text)))
        }
    }
}

/// A defined name, as the panel lists it.
#[derive(Clone, PartialEq, Eq)]
pub struct NameEntry {
    pub name: Validated<DefinedName>,
    /// The cells as a formula of the active sheet writes them, `C2:C8`, with
    /// the sheet in front when it is another one. Empty when `place` is `None`.
    pub reference: String,
    /// Where the cells stand now. `None` once they are all gone, and a formula
    /// that reads the name shows `#REF!`.
    pub place: Option<NamePlace>,
}

impl std::fmt::Debug for NameEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NameEntry")
            .field("name", &self.name)
            .field("reference", &RedactedChars::of(&self.reference))
            .field("place", &self.place)
            .finish()
    }
}

/// How many formulas use a defined name.
pub enum Formulas {}

impl ambre_core::NarrowCount for Formulas {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FormulaCount");
}

/// Where the cells of a defined name stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamePlace {
    pub sheet: Id<Sheet>,
    pub range: CellRect,
}

/// Where the user asks to go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GoTo {
    /// These cells of the active sheet.
    Cells(CellRect),
    /// The cells of a name, on whichever sheet they stand.
    Name(Validated<DefinedName>),
}

/// Why a text cannot be a sheet name (`TRAME-234`). The rule is Excel's, so
/// a workbook written here opens there under the same names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SheetNameRefusal {
    /// Nothing is left once the spaces at both ends are trimmed.
    #[error("a sheet name cannot be empty")]
    Empty,
    /// More than [`SheetName::MAX_CHARS`] characters.
    #[error("a sheet name cannot be longer than 31 characters")]
    TooLong,
    /// A character a sheet name cannot hold.
    #[error("a sheet name cannot contain {0:?}")]
    Forbidden(char),
    /// An apostrophe as the first or the last character. A formula quotes a
    /// sheet name with apostrophes.
    #[error("a sheet name cannot start or end with an apostrophe")]
    EdgeApostrophe,
}

/// The display name of a Trame sheet, the label of its tab (`trame-sheets`).
/// A formula names a sheet by it (`'My Sheet'!A1`), and the document stores a
/// sheet by its id, never by it.
///
/// [`SheetName::new`] holds the rule a create or a rename obeys (`TRAME-234`).
/// [`SheetName::stored`] wraps a name a formula or the document holds, and
/// [`SheetName::numbered`] is the fallback a stored name the rule refuses
/// reads as (`TRAME-235`). Uniqueness compares [`SheetName::key`], which
/// ignores case (`TRAME-078`). `Debug` prints the length alone, so a log
/// carries none of the name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetName(Redacted<String>);

/// The comparison key of a [`SheetName`]: the name with its case folded. Two
/// names with one key are one name to the uniqueness rule and to a formula
/// qualifier (`TRAME-078`, `TRAME-236`). Its `Debug` form is the length too.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetNameKey(Redacted<String>);

impl SheetName {
    /// The most characters a sheet name holds.
    pub const MAX_CHARS: Len<ambre_core::Char> = Len::<ambre_core::Char>::new(31);

    /// The characters a sheet name cannot hold. A `:` or a bracket would read
    /// as reference syntax, and the rest are Excel's.
    pub const FORBIDDEN: [char; 7] = [':', '\\', '/', '?', '*', '[', ']'];

    /// The name `text` is, trimmed of its spaces at both ends.
    ///
    /// # Errors
    ///
    /// [`SheetNameRefusal`] when the trimmed text breaks the rule.
    pub fn new(text: &str) -> Result<Self, SheetNameRefusal> {
        let text = text.trim();
        if text.is_empty() {
            return Err(SheetNameRefusal::Empty);
        }
        if ambre_core::char_len(text) > Self::MAX_CHARS {
            return Err(SheetNameRefusal::TooLong);
        }
        if let Some(c) = text.chars().find(|c| Self::FORBIDDEN.contains(c)) {
            return Err(SheetNameRefusal::Forbidden(c));
        }
        if text.starts_with('\'') || text.ends_with('\'') {
            return Err(SheetNameRefusal::EdgeApostrophe);
        }
        Ok(Self(Redacted::new(text.to_owned())))
    }

    /// The name a document or a formula already holds, kept verbatim. An
    /// older build, a concurrent peer or an import may have stored a name the
    /// rule refuses; [`SheetName::obeyed`] tells which. Only a create or a
    /// rename goes through [`SheetName::new`].
    pub fn stored(text: String) -> Self {
        Self(Redacted::new(text))
    }

    /// The name a sheet whose document holds none shows: its id, verbatim.
    pub fn of_id(id: &Id<Sheet>) -> Self {
        Self::stored(id.as_str().to_owned())
    }

    /// Whether this name obeys the rule of a create or a rename as it is
    /// spelled, spaces included (`TRAME-234`).
    pub fn obeyed(&self) -> bool {
        Self::new(self.as_str()).is_ok_and(|name| name.0 == self.0)
    }

    /// The name `Sheet<n>`, the fallback a stored name the rule refuses reads
    /// as, `n` the position of its tab from 1 (`TRAME-235`). It obeys the
    /// rule for any `n`.
    pub fn numbered(n: usize) -> Self {
        Self(Redacted::new(format!("Sheet{n}")))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The key uniqueness and qualifier lookup compare (`TRAME-078`).
    pub fn key(&self) -> SheetNameKey {
        SheetNameKey(Redacted::new(self.0.as_str().to_lowercase()))
    }

    /// The first ` (n)` variant of this name, from `n = 2`, whose key `taken`
    /// refuses. The name is cut first where the suffix would pass
    /// [`SheetName::MAX_CHARS`], so a valid name yields a valid variant.
    pub fn free_variant(&self, taken: impl Fn(&SheetNameKey) -> bool) -> Self {
        (2_u64..)
            .map(|n| {
                let suffix = format!(" ({n})");
                let room = Self::MAX_CHARS.saturating_sub(ambre_core::char_len(&suffix));
                let base: String = self.0.as_str().chars().take(room.to_usize()).collect();
                Self(Redacted::new(format!("{}{suffix}", base.trim_end())))
            })
            .find(|candidate| !taken(&candidate.key()))
            .unwrap_or_else(|| self.clone())
    }
}

/// The name of the sheet a new workbook holds, `Sheet1`.
impl Default for SheetName {
    fn default() -> Self {
        Self::numbered(1)
    }
}

impl std::fmt::Display for SheetName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.as_str())
    }
}
