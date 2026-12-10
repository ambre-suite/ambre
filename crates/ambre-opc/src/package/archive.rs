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
