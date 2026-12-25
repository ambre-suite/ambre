//! The metadata a WebP file loses before a message carries it
//! (`features/ambre-spec-murmure-attachments.md section 3`).
//!
//! No page stores a WebP file, so the reader of `picture` still refuses one.

use ambre_core::{MediaBytes, Payload};

use super::picture::{EXIF_ID, exif_orientation, orientation_segment};
use crate::message::Orientation;

/// Where the chunks start: after `RIFF`, the size of the file and `WEBP`.
const CHUNKS: usize = 12;

/// The bits of the `VP8X` chunk that announce an EXIF and an XMP chunk.
const ANNOUNCED: u8 = 0x0C;

/// The bit that announces an EXIF chunk alone.
const EXIF: u8 = 0x08;

/// `bytes` without the EXIF and XMP chunks of a WebP file, its pixels
/// untouched. An EXIF chunk that holds the orientation alone takes the place
/// of one that turns the picture. `None` for a file that is no WebP this
/// reader can walk.
#[must_use]
pub fn stripped(bytes: &Payload<MediaBytes>) -> Option<Payload<MediaBytes>> {
    stripped_in(bytes.as_bytes()).map(Payload::new)
}

/// The kernel of [`stripped`]: a walk of the chunks over plain bytes.
fn stripped_in(bytes: &[u8]) -> Option<Vec<u8>> {
    let head = bytes.get(..CHUNKS)?;
    if !head.starts_with(b"RIFF") || !head.ends_with(b"WEBP") {
        return None;
    }
    let mut out = head.to_vec();
    let mut flags = None;
    let mut at = CHUNKS;
    while at < bytes.len() {
        let kind = bytes.get(at..at + 4)?;
        let len = u32::from_le_bytes(bytes.get(at + 4..at + 8)?.try_into().ok()?);
        let start = at + 8;
        // A chunk of an odd length carries one byte of padding.
        let end = start.checked_add(usize::try_from(len).ok()?)?;
        let data = bytes.get(start..end)?;
        let next = end.checked_add(end % 2)?.min(bytes.len());
        match kind {
            b"XMP " => {}
            b"EXIF" => {
                let turn = exif_orientation(data.strip_prefix(EXIF_ID.as_slice()).unwrap_or(data));
                if turn != Orientation::Upright {
                    let alone = orientation_segment(turn);
                    let tiff = alone.get(10..)?;
                    out.extend_from_slice(b"EXIF");
                    out.extend_from_slice(&u32::try_from(tiff.len()).ok()?.to_le_bytes());
                    out.extend_from_slice(tiff);
                    *out.get_mut(flags?)? |= EXIF;
                }
            }
            _ => {
                if kind == b"VP8X" {
                    flags = Some(out.len() + 8);
                }
                out.extend_from_slice(bytes.get(at..next)?);
                if let (b"VP8X", Some(flags)) = (kind, flags) {
                    *out.get_mut(flags)? &= !ANNOUNCED;
                }
            }
        }
        at = next;
    }
    let size = u32::try_from(out.len() - 8).ok()?;
    out.get_mut(4..8)?.copy_from_slice(&size.to_le_bytes());
    Some(out)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "webp_tests.rs"]
mod tests;
