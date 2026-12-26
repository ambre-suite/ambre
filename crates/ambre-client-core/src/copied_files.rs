//! The files a copy of pictures still owes, whichever engine made it.
//!
//! The address of a stored file is keyed by its document, so another one
//! cannot read what it names. A copy therefore carries the files too, fetched
//! once the first answer has left.

use ambre_core::index::Len;
use ambre_core::{Byte, ContentHash, MediaBytes, Payload, Validated};

/// The most bytes of stored files one copy carries
/// (`ambre-spec-budgets.md section 6`). The page encodes the copy in base64 on
/// its own thread, and another tab reads no private bytes past twice this.
pub const COPIED_FILES_MAX: Len<Byte> = Len::<Byte>::new(16 * 1024 * 1024);

/// The files still to fetch for one copy, and the room left for them.
pub struct OwedFiles {
    /// The addresses, the next one last.
    owed: Vec<Validated<ContentHash>>,
    /// The bytes of the files that came.
    held: Len<Byte>,
}

/// What became of the file a copy asked for.
pub enum TakenFile {
    /// It did not come.
    Missing,
    /// It is the file of this address, and the copy has room for it.
    Whole(Validated<ContentHash>, Payload<MediaBytes>),
    /// It passes [`COPIED_FILES_MAX`]. It stays out, and so does each file
    /// after it: their addresses, and nothing is owed any more.
    TooLarge(Vec<Validated<ContentHash>>),
}

impl OwedFiles {
    /// The files `named` shows, each once. `None` when it shows none.
    pub fn of(named: impl Iterator<Item = Validated<ContentHash>>) -> Option<Self> {
        let mut owed: Vec<_> = named.collect();
        owed.sort_unstable();
        owed.dedup();
        (!owed.is_empty()).then_some(Self {
            owed,
            held: Len::<Byte>::ZERO,
        })
    }

    /// The address of the next file to fetch, `None` once each was. One file
    /// is on its way at a time, so a copy never holds more than its bound.
    #[must_use]
    pub fn next_file(&self) -> Option<&Validated<ContentHash>> {
        self.owed.last()
    }

    /// Take the file [`Self::next_file`] names, `None` when it did not come.
    pub fn take(&mut self, file: Option<Payload<MediaBytes>>) -> TakenFile {
        let (Some(address), Some(file)) = (self.owed.pop(), file) else {
            return TakenFile::Missing;
        };
        let held = self.held + Len::<Byte>::of(file.as_bytes().len());
        if held > COPIED_FILES_MAX {
            let mut left = std::mem::take(&mut self.owed);
            left.push(address);
            return TakenFile::TooLarge(left);
        }
        self.held = held;
        TakenFile::Whole(address, file)
    }
}
