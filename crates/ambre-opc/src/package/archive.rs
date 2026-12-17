//! The ZIP archive under the bounds of a hostile package, which the OPC and
//! the OpenDocument packages share.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use ambre_core::{Count, Octets, Payload};

use crate::{MAX_INFLATED, MAX_PART_SIZE, MAX_PARTS, OpcError, PackageParts, PartBytes, PartName};

/// An open ZIP archive under the bounds of a hostile package: the bytes read
/// so far count against [`MAX_INFLATED`]. A part inflates only when a reader
/// asks for it, so a picture a reader drops costs nothing.
///
/// The archive knows no index of a format. The OPC [`Package`](crate::Package) and the
/// OpenDocument [`odf::OdfPackage`](crate::odf::OdfPackage) each read their own over it.
pub struct Archive<'a> {
    archive: zip::ZipArchive<Cursor<&'a [u8]>>,
    /// Each part's index in the archive, by its lower-case name.
    index: BTreeMap<String, usize>,
    inflated: Count<Octets>,
}

/// The eight bytes an OLE compound file opens on.
pub(super) const COMPOUND_FILE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

impl<'a> Archive<'a> {
    /// The archive `bytes` hold.
    ///
    /// # Errors
    ///
    /// [`OpcError::CompoundFile`] for a legacy or sealed document,
    /// [`OpcError::NotAZip`] and [`OpcError::TooManyParts`].
    pub fn open(bytes: &'a [u8]) -> Result<Self, OpcError> {
        if bytes.starts_with(&COMPOUND_FILE) {
            return Err(OpcError::CompoundFile);
        }
        // The reader decodes every central entry the end record declares, so
        // the count is checked first, off every record it could pick
        // (`INTEROP-029`).
        if declared_parts(bytes) > MAX_PARTS {
            return Err(OpcError::TooManyParts);
        }
        let archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| OpcError::NotAZip)?;
        if Count::<PackageParts>::of(archive.len()) > MAX_PARTS {
            return Err(OpcError::TooManyParts);
        }
        // `file_names` walks the archive in the order of its index.
        let index = archive
            .file_names()
            .zip(0..)
            .filter_map(|(name, at)| Some((name.ok()?.to_ascii_lowercase(), at)))
            .collect::<BTreeMap<_, _>>();
        Ok(Self {
            archive,
            index,
            inflated: Count::ZERO,
        })
    }

    /// Whether the archive holds the part `name`.
    #[must_use]
    pub fn contains(&self, name: &PartName) -> bool {
        self.index.contains_key(&name.key())
    }

    /// The name of every part, in archive order. A folder entry and a name
    /// that climbs out of the package are left out. So is a name that is not
    /// UTF-8: no part a codec reads has one.
    #[must_use]
    pub fn part_names(&self) -> Vec<PartName> {
        self.archive
            .file_names()
            .filter_map(Result::ok)
            .filter(|name| !name.ends_with('/'))
            .filter_map(|name| PartName::new(&name))
            .collect()
    }

    /// The bytes of the part `name`, or `None` when the archive holds none.
    ///
    /// # Errors
    ///
    /// [`OpcError::TooLarge`] when the part inflates past [`MAX_PART_SIZE`].
    /// The same error when the parts read so far pass [`MAX_INFLATED`].
    /// [`OpcError::UnreadablePart`] for a part stored encrypted or with a
    /// method the layer does not link.
    pub fn part(&mut self, name: &PartName) -> Result<Option<Payload<PartBytes>>, OpcError> {
        let Some(&at) = self.index.get(&name.key()) else {
            return Ok(None);
        };
        let file = self
            .archive
            .by_index(at)
            .map_err(|_| OpcError::UnreadablePart)?;
        if file.encrypted() {
            return Err(OpcError::UnreadablePart);
        }
        let left = MAX_INFLATED.minus(self.inflated);
        let cap = if MAX_PART_SIZE < left {
            MAX_PART_SIZE
        } else {
            left
        };
        let mut bytes = Vec::new();
        // One byte past the cap tells a part at the cap from one past it,
        // whatever size the archive's header claims.
        file.take(cap.get().saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|_| OpcError::UnreadablePart)?;
        let read = Payload::<PartBytes>::new(bytes);
        if read.len() > cap {
            let bound = if cap == MAX_PART_SIZE {
                MAX_PART_SIZE
            } else {
                MAX_INFLATED
            };
            return Err(OpcError::TooLarge(bound));
        }
        self.inflated = self.inflated.plus(read.len());
        Ok(Some(read))
    }
}

/// The signature of the end of central directory record.
const END_RECORD: [u8; 4] = [0x50, 0x4B, 0x05, 0x06];
/// The signature of the ZIP64 end record locator, 20 bytes before the end
/// record.
const END64_LOCATOR: [u8; 4] = [0x50, 0x4B, 0x06, 0x07];
/// The signature of the ZIP64 end of central directory record.
const END64_RECORD: [u8; 4] = [0x50, 0x4B, 0x06, 0x06];
/// The fixed bytes of an end record, before its comment.
const END_RECORD_LEN: usize = 22;
/// The longest comment an end record may carry.
const COMMENT_MAX: usize = 0xFFFF;

/// The most parts any end record of `bytes` declares. A reader searches back
/// from the end for the record. It may settle on any candidate within the
/// reach of a comment, so each one counts. A record that defers to ZIP64 counts
/// the ZIP64 record it locates, and one that locates none counts as past any
/// bound.
fn declared_parts(bytes: &[u8]) -> Count<PackageParts> {
    let Some(last) = bytes.len().checked_sub(END_RECORD_LEN) else {
        return Count::ZERO;
    };
    let first = last.saturating_sub(COMMENT_MAX);
    (first..=last)
        .rev()
        .filter(|&at| bytes.get(at..at + 4) == Some(&END_RECORD[..]))
        .map(|at| Count::<PackageParts>::of(record_parts(bytes, at)))
        .max()
        .unwrap_or(Count::ZERO)
}

/// The parts the end record at `at` declares: its total of entries, or the
/// total of the ZIP64 record it defers to.
fn record_parts(bytes: &[u8], at: usize) -> usize {
    let total = u16_at(bytes, at + 10).unwrap_or(u16::MAX);
    let on_disk = u16_at(bytes, at + 8).unwrap_or(u16::MAX);
    if total != u16::MAX && on_disk != u16::MAX {
        return usize::from(total.max(on_disk));
    }
    let zip64 = at
        .checked_sub(20)
        .filter(|&locator| bytes.get(locator..locator + 4) == Some(&END64_LOCATOR[..]))
        .and_then(|locator| u64_at(bytes, locator + 8))
        .and_then(|offset| usize::try_from(offset).ok())
        .filter(|&record| bytes.get(record..record.saturating_add(4)) == Some(&END64_RECORD[..]))
        .and_then(|record| Some(u64_at(bytes, record + 24)?.max(u64_at(bytes, record + 32)?)));
    zip64.map_or(usize::MAX, |parts| {
        usize::try_from(parts).unwrap_or(usize::MAX)
    })
}

/// The little-endian `u16` at `at`.
fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

/// The little-endian `u64` at `at`.
fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        bytes.get(at..at.checked_add(8)?)?.try_into().ok()?,
    ))
}
