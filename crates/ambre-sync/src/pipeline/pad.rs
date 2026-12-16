//! The size buckets a sealed Murmure update takes (`ZK-067`).
//!
//! The relay reads the length of every ciphertext. The length of a Murmure
//! message tells a short reply from a paragraph or a pasted link (audit
//! `AI-04`). So the plaintext of a padded update grows to the next bucket:
//! a power of two from 256 bytes, then a multiple of 1 MiB. The padding sits
//! inside the ciphertext, behind the length of the body it pads.

use ambre_core::{Count, Octets};

use super::seal::{CompressionVersion, PipelineError};

/// Whether a sealed update takes a size from the buckets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Padding {
    /// The plaintext keeps its own size: an update of Trame, Toile or Prose.
    Exact,
    /// The plaintext grows to its bucket: an update of Murmure (`ZK-067`).
    Buckets,
}

/// The smallest bucket.
const BUCKET_FLOOR: Count<Octets> = Count::<Octets>::new(256);

/// Past it, a bucket is the next multiple of it.
const BUCKET_STEP: Count<Octets> = Count::<Octets>::new(1 << 20);

/// The bytes that hold the length of the padded body, little-endian.
const LENGTH_BYTES: usize = 4;

/// The size of the bucket a plaintext of `len` bytes takes.
#[must_use]
pub(super) fn bucket(len: Count<Octets>) -> Count<Octets> {
    if len <= BUCKET_FLOOR {
        return BUCKET_FLOOR;
    }
    if len <= BUCKET_STEP {
        return len
            .get()
            .checked_next_power_of_two()
            .map_or(BUCKET_STEP, Count::<Octets>::new);
    }
    let steps = len.get().div_ceil(BUCKET_STEP.get());
    Count::<Octets>::new(steps.saturating_mul(BUCKET_STEP.get()))
}

/// The plaintext of `body` under `version`. It opens with the version byte.
/// The body follows as it stands, or behind its length and with zeros to the
/// bucket.
///
/// # Errors
/// [`PipelineError::TooLong`] for a body whose length four bytes cannot hold.
pub(super) fn plaintext(
    version: CompressionVersion,
    body: &[u8],
    padding: Padding,
) -> Result<Vec<u8>, PipelineError> {
    match padding {
        Padding::Exact => {
            let mut out = Vec::with_capacity(body.len().saturating_add(1));
            out.push(version.byte());
            out.extend_from_slice(body);
            Ok(out)
        }
        Padding::Buckets => {
            let length = u32::try_from(body.len()).map_err(|_| PipelineError::TooLong)?;
            let used = body.len().saturating_add(1 + LENGTH_BYTES);
            let size = usize::try_from(bucket(Count::<Octets>::of(used)).get())
                .map_err(|_| PipelineError::TooLong)?;
            let mut out = Vec::with_capacity(size);
            out.push(version.padded().byte());
            out.extend_from_slice(&length.to_le_bytes());
            out.extend_from_slice(body);
            out.resize(size, 0);
            Ok(out)
        }
    }
}

/// The version and the body a plaintext holds, the padding left out.
///
/// # Errors
/// [`PipelineError::Decompress`] for an empty plaintext, or a padded one
/// whose length runs past its end; [`PipelineError::UnknownVersion`] for a
/// version no build writes.
pub(super) fn body_of(plaintext: &[u8]) -> Result<(CompressionVersion, &[u8]), PipelineError> {
    let (version, rest) = plaintext.split_first().ok_or(PipelineError::Decompress)?;
    let version = CompressionVersion::from_byte(*version)?;
    if !version.is_padded() {
        return Ok((version, rest));
    }
    let (length, rest) = rest
        .split_first_chunk::<LENGTH_BYTES>()
        .ok_or(PipelineError::Decompress)?;
    let length =
        usize::try_from(u32::from_le_bytes(*length)).map_err(|_| PipelineError::Decompress)?;
    let body = rest.get(..length).ok_or(PipelineError::Decompress)?;
    Ok((version.unpadded(), body))
}

/// The unit tests of the buckets.
#[cfg(test)]
#[path = "pad_tests.rs"]
mod tests;
