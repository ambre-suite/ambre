//! The CSV delimiter a read or a write takes, and the size a CSV file may
//! hold.

use ambre_core::{Count, Octets, Refused, Refuses};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A byte refused as a CSV field separator: the double quote, CR, LF, or a
/// byte outside ASCII. The marker of its [`Refused<DelimiterByte>`], which
/// echoes the byte.
pub enum DelimiterByte {}

impl Refuses for DelimiterByte {
    type Raw = u8;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("InvalidCsvDelimiter");

    fn message(raw: &Self::Raw, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "byte {raw:#04x} cannot separate CSV fields")
    }
}

/// The largest CSV file an import reads: 8 MiB. The Trame import refuses a
/// file past it before any work.
///
/// A sheet of ten columns fills it with about 840 000 cells. The Office
/// module reads an Excel sheet of as many cells under its part bound. It
/// also holds the 100 000 rows of the grid at ten columns of short text. The
/// bound sets the dearest call of the tables module, so the tables answer
/// deadline is measured on a file at it (`ARCH-128`,
/// `ambre-spec-budgets.md section 8`).
pub const CSV_MAX_SIZE: Count<Octets> = Count::<Octets>::new(8 * 1024 * 1024);

/// The byte that separates the fields of a CSV record (`trame-import-export`).
/// It is an ASCII byte other than the double quote, which opens a quoted
/// field, and CR and LF, which end a record. A byte outside ASCII would cut a
/// UTF-8 character in two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CsvDelimiter(u8);

impl CsvDelimiter {
    pub const COMMA: Self = Self(b',');
    pub const SEMICOLON: Self = Self(b';');
    pub const TAB: Self = Self(b'\t');

    /// The separator `byte` is.
    ///
    /// # Errors
    ///
    /// [`Refused<DelimiterByte>`] for the double quote, CR, LF and any byte
    /// outside ASCII.
    pub const fn new(byte: u8) -> Result<Self, Refused<DelimiterByte>> {
        match byte {
            b'"' | b'\r' | b'\n' | 0x80.. => Err(Refused::new(byte)),
            _ => Ok(Self(byte)),
        }
    }

    /// The byte a CSV reader or writer is configured with.
    pub const fn byte(self) -> u8 {
        self.0
    }
}

impl Serialize for CsvDelimiter {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.0)
    }
}

/// Read through [`CsvDelimiter::new`], so a request never carries a separator
/// the reader would refuse.
impl<'de> Deserialize<'de> for CsvDelimiter {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let byte = u8::deserialize(deserializer)?;
        Self::new(byte).map_err(serde::de::Error::custom)
    }
}
