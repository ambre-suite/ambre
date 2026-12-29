//! The metadata a stored picture leaves out, and the orientation it keeps.

use ambre_core::{MediaBytes, Payload};

use super::shown::MediaFailure;
use crate::jpeg::Orientation;

/// The orientation a JPEG's EXIF states, or upright for any other file.
#[must_use]
pub fn orientation_of(bytes: &Payload<MediaBytes>) -> Orientation {
    orientation_in(bytes.as_bytes())
}

/// The kernel of [`orientation_of`], over the bytes a strip walks too.
fn orientation_in(bytes: &[u8]) -> Orientation {
    let mut at = JPEG_SOI.len();
    if !bytes.starts_with(&JPEG_SOI) {
        return Orientation::Upright;
    }
    while let Some((marker, payload, next)) = jpeg_segment(bytes, at) {
        if marker == APP1
            && let Some(tiff) = payload.strip_prefix(EXIF_ID.as_slice())
        {
            return exif_orientation(tiff);
        }
        if marker == SOS {
            break;
        }
        at = next;
    }
    Orientation::Upright
}

/// The orientation the EXIF block `tiff` states, or upright.
///
/// The tag counts when it holds one short value from 1 to 8. The images module
/// reads the tag of a decode with a looser rule. The two agree on a stored
/// file, whose tag [`orientation_segment`] wrote.
#[must_use]
pub fn exif_orientation(tiff: &[u8]) -> Orientation {
    const TAG: u16 = 0x0112;
    const SHORT: u16 = 3;
    let big = match tiff.get(..4) {
        Some(b"MM\0*") => true,
        Some(b"II*\0") => false,
        _ => return Orientation::Upright,
    };
    let read16 = |at: usize| -> Option<u16> {
        let pair: [u8; 2] = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if big {
            u16::from_be_bytes(pair)
        } else {
            u16::from_le_bytes(pair)
        })
    };
    let read32 = |at: usize| -> Option<u32> {
        let quad: [u8; 4] = tiff.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if big {
            u32::from_be_bytes(quad)
        } else {
            u32::from_le_bytes(quad)
        })
    };
    let found = || -> Option<u16> {
        let ifd = usize::try_from(read32(4)?).ok()?;
        let mut entry = ifd.checked_add(2)?;
        for _ in 0..read16(ifd)? {
            // An entry the block does not hold whole ends the read.
            tiff.get(entry..entry.checked_add(12)?)?;
            if read16(entry)? == TAG && read16(entry + 2)? == SHORT && read32(entry + 4)? == 1 {
                return read16(entry + 8);
            }
            entry += 12;
        }
        None
    };
    found().map_or(Orientation::Upright, Orientation::of_exif)
}

pub(super) const JPEG_SOI: [u8; 2] = [0xFF, 0xD8];
const APP1: u8 = 0xE1;
const SOS: u8 = 0xDA;
/// What opens the EXIF block of a JPEG, and of some WebP files.
pub const EXIF_ID: [u8; 6] = *b"Exif\0\0";
pub(super) const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The JPEG segment at `at`: its marker, its payload and where the next one
/// starts. `None` past the end, or on bytes that are no segment.
fn jpeg_segment(bytes: &[u8], at: usize) -> Option<(u8, &[u8], usize)> {
    let [0xFF, marker] = *bytes.get(at..at + 2)? else {
        return None;
    };
    let len = usize::from(u16::from_be_bytes(
        bytes.get(at + 2..at + 4)?.try_into().ok()?,
    ));
    let payload = bytes.get(at + 4..(at + 2).checked_add(len)?)?;
    Some((marker, payload, at + 2 + len))
}

/// Whether a JPEG segment of `marker` carries metadata a stored picture
/// leaves out. Those are the EXIF and XMP of APP1, the APP3 to APP12 and
/// APP15 segments, IPTC in APP13, and a comment. The JFIF header, the ICC
/// profile of APP2 and the colour transform of APP14 decode the picture,
/// and stay.
fn is_metadata(marker: u8) -> bool {
    matches!(marker, 0xE1 | 0xE3..=0xED | 0xEF | 0xFE)
}

/// `bytes` with the metadata a stored picture leaves out removed, the
/// pixels untouched.
///
/// A JPEG loses its EXIF, XMP, IPTC and comment segments: the location, the
/// device and the dates they hold. A minimal EXIF segment holding its
/// orientation alone takes their place, so it shows as it was taken. A PNG
/// loses its text, time and EXIF chunks.
///
/// # Errors
///
/// [`MediaFailure::Undecodable`] for a file that is neither a PNG nor a
/// JPEG this reader can walk.
pub fn stripped(bytes: &Payload<MediaBytes>) -> Result<Payload<MediaBytes>, MediaFailure> {
    turned(bytes, orientation_of(bytes))
}

/// [`stripped`], the picture stated to turn by `turn` in place of what its
/// file says. A PNG holds no turn, so it stays upright.
///
/// # Errors
///
/// Those of [`stripped`].
pub fn turned(
    bytes: &Payload<MediaBytes>,
    turn: Orientation,
) -> Result<Payload<MediaBytes>, MediaFailure> {
    stripped_in(bytes.as_bytes(), turn).map(Payload::new)
}

/// The kernel of [`turned`]: a walk of the segments over plain bytes.
fn stripped_in(bytes: &[u8], turn: Orientation) -> Result<Vec<u8>, MediaFailure> {
    if bytes.starts_with(&PNG_SIGNATURE) {
        return stripped_png(bytes);
    }
    if !bytes.starts_with(&JPEG_SOI) {
        return Err(MediaFailure::Undecodable);
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&JPEG_SOI);
    if turn != Orientation::Upright {
        out.extend_from_slice(&orientation_segment(turn));
    }
    let mut at = JPEG_SOI.len();
    loop {
        let (marker, _, next) = jpeg_segment(bytes, at).ok_or(MediaFailure::Undecodable)?;
        if marker == SOS {
            // The scan and every byte after it are the pixels: kept whole.
            out.extend_from_slice(bytes.get(at..).ok_or(MediaFailure::Undecodable)?);
            return Ok(out);
        }
        if !is_metadata(marker) {
            out.extend_from_slice(bytes.get(at..next).ok_or(MediaFailure::Undecodable)?);
        }
        at = next;
    }
}

/// An APP1 segment whose EXIF holds one tag: the orientation.
#[must_use]
pub fn orientation_segment(turn: Orientation) -> [u8; 36] {
    let mut segment = [0u8; 36];
    let head: [u8; 26] = [
        0xFF, APP1, 0x00, 0x22, b'E', b'x', b'i', b'f', 0, 0, // marker, length, identifier
        b'M', b'M', 0x00, 0x2A, 0x00, 0x00, 0x00, 0x08, // big-endian TIFF, IFD at 8
        0x00, 0x01, // one entry
        0x01, 0x12, 0x00, 0x03, // tag 0x0112, type SHORT
        0x00, 0x00, // the high half of the count
    ];
    let [high, low] = turn.exif().to_be_bytes();
    let tail: [u8; 10] = [
        0x00, 0x01, // the low half of the count: one value
        high, low, 0x00, 0x00, // the value, padded
        0x00, 0x00, 0x00, 0x00, // no next IFD
    ];
    segment[..26].copy_from_slice(&head);
    segment[26..].copy_from_slice(&tail);
    segment
}

/// A PNG without its `tEXt`, `zTXt`, `iTXt`, `tIME` and `eXIf` chunks. Each
/// chunk kept is copied with its own CRC, so nothing is recomputed.
fn stripped_png(bytes: &[u8]) -> Result<Vec<u8>, MediaFailure> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&PNG_SIGNATURE);
    let mut at = PNG_SIGNATURE.len();
    while at < bytes.len() {
        let len = bytes
            .get(at..at + 4)
            .and_then(|b| b.try_into().ok())
            .map(u32::from_be_bytes)
            .ok_or(MediaFailure::Undecodable)?;
        let end = usize::try_from(len)
            .ok()
            .and_then(|len| at.checked_add(12)?.checked_add(len))
            .filter(|end| *end <= bytes.len())
            .ok_or(MediaFailure::Undecodable)?;
        let kind = bytes.get(at + 4..at + 8).ok_or(MediaFailure::Undecodable)?;
        if !matches!(kind, b"tEXt" | b"zTXt" | b"iTXt" | b"tIME" | b"eXIf") {
            out.extend_from_slice(bytes.get(at..end).ok_or(MediaFailure::Undecodable)?);
        }
        if kind == b"IEND" {
            return Ok(out);
        }
        at = end;
    }
    Err(MediaFailure::Undecodable)
}

/// The tests of the orientation reader, against the `image` crate.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "metadata_tests.rs"]
mod tests;
