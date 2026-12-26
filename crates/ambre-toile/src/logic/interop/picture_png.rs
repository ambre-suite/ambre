//! The PNG files the board writes itself: the thumbnail of a picture, and a
//! WebP picture stored as PNG.
//!
//! The Main instance links no PNG codec. The images module decodes each file
//! a user brings (`TOILE-IO-131`). What stays here is what an open board
//! needs at once, offline too: the thumbnails its document holds.
//!
//! So the reader takes the PNG a build of Ambre writes and no other: eight
//! bits a channel, no palette and no interlace. Any other file answers
//! `None`, as damaged bytes do.

use ambre_client_core::FileBytes;
use ambre_convert::images::{Pixels, THUMB_EDGE};
use ambre_core::{Image, Payload, Px, Size, ThumbnailPng};

/// The eight bytes every PNG file starts with.
const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";

/// The bytes of one pixel of a [`Pixels`].
const RGBA: usize = 4;

/// How a PNG line predicts each sample, from its neighbours.
#[derive(Clone, Copy)]
enum Filter {
    Nothing,
    Left,
    Above,
    Average,
    Paeth,
}

impl Filter {
    /// The filters in the order of their codes, which PNG fixes.
    const ALL: [Self; 5] = [
        Self::Nothing,
        Self::Left,
        Self::Above,
        Self::Average,
        Self::Paeth,
    ];
}

/// The PNG file of `pixels`, or `None` when the samples do not fill the size.
pub(super) fn encode(pixels: &Pixels) -> Option<Payload<FileBytes>> {
    let (width, height) = (pixels.size.width.get(), pixels.size.height.get());
    let samples = pixels.rgba.as_bytes();
    let line = usize::try_from(width).ok()?.checked_mul(RGBA)?;
    let whole = line.checked_mul(usize::try_from(height).ok()?)?;
    if samples.len() != whole || whole == 0 {
        return None;
    }
    let mut packed = fdeflate::Compressor::new(Vec::new()).ok()?;
    let mut above = vec![0u8; line];
    let (mut best, mut tried) = (Vec::with_capacity(line), Vec::with_capacity(line));
    for row in samples.chunks_exact(line) {
        // The filter whose line lies nearest to zero packs best, as each PNG
        // encoder assumes.
        let mut chosen = (u64::MAX, 0);
        for (code, filter) in (0u8..).zip(Filter::ALL) {
            tried.clear();
            tried.extend(row.iter().enumerate().map(|(i, &sample)| {
                let near = Near::of(row, &above, i, RGBA);
                sample.wrapping_sub(near.predict(filter))
            }));
            let weight = tried
                .iter()
                .map(|&b| u64::from(b.cast_signed().unsigned_abs()))
                .sum();
            if weight < chosen.0 {
                chosen = (weight, code);
                std::mem::swap(&mut best, &mut tried);
            }
        }
        packed.write_data(&[chosen.1]).ok()?;
        packed.write_data(&best).ok()?;
        above.copy_from_slice(row);
    }
    let packed = packed.finish().ok()?;

    let mut out = SIGNATURE.to_vec();
    let [w, h] = [width.to_be_bytes(), height.to_be_bytes()];
    // Eight bits a channel, RGBA, then the one compression, the one filter
    // set and no interlace.
    put_chunk(
        &mut out,
        *b"IHDR",
        &[&w[..], &h[..], &[8, 6, 0, 0, 0]].concat(),
    )?;
    put_chunk(&mut out, *b"IDAT", &packed)?;
    put_chunk(&mut out, *b"IEND", &[])?;
    Some(Payload::new(out))
}

/// The pixels of a stored thumbnail, or `None` when its bytes do not decode,
/// or when a side passes the thumbnail edge.
///
/// A peer writes the thumbnail, and a small PNG may declare a huge picture.
/// So the header is read first, and the inflate stops at the samples it
/// declares (`TOILE-307`, `ambre-spec-budgets.md section 6`).
pub(super) fn decode_thumbnail(thumb: &Payload<ThumbnailPng>) -> Option<Pixels> {
    let mut rest = thumb.as_bytes().strip_prefix(&SIGNATURE)?;
    let (name, header) = take_chunk(&mut rest)?;
    let (&[w0, w1, w2, w3, h0, h1, h2, h3], &[8, colour, 0, 0, 0]) = header.split_first_chunk()?
    else {
        return None;
    };
    let width = Px::<Image>::new(u32::from_be_bytes([w0, w1, w2, w3]));
    let height = Px::<Image>::new(u32::from_be_bytes([h0, h1, h2, h3]));
    let sides = Px::new(1)..=THUMB_EDGE;
    if name != *b"IHDR" || !sides.contains(&width) || !sides.contains(&height) {
        return None;
    }
    // Grey, colour, grey with alpha, colour with alpha.
    let channels: usize = match colour {
        0 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    let mut packed = Vec::new();
    loop {
        match take_chunk(&mut rest)? {
            (name, data) if name == *b"IDAT" => packed.extend_from_slice(data),
            (name, _) if name == *b"IEND" => break,
            _ => {}
        }
    }
    let line = usize::try_from(width.get()).ok()? * channels;
    let whole = (line + 1) * usize::try_from(height.get()).ok()?;
    let mut filtered = fdeflate::decompress_to_vec_bounded(&packed, whole).ok()?;
    if filtered.len() != whole {
        return None;
    }
    let mut rgba = Vec::new();
    let mut above = vec![0u8; line];
    for row in filtered.chunks_exact_mut(line + 1) {
        let (&mut code, row) = row.split_first_mut()?;
        let filter = *Filter::ALL.get(usize::from(code))?;
        for i in 0..line {
            let predicted = Near::of(row, &above, i, channels).predict(filter);
            let sample = row.get_mut(i)?;
            *sample = sample.wrapping_add(predicted);
        }
        rgba.extend(row.chunks_exact(channels).flat_map(|pixel| match *pixel {
            [l] => [l, l, l, u8::MAX],
            [l, a] => [l, l, l, a],
            [r, g, b] => [r, g, b, u8::MAX],
            [r, g, b, a] => [r, g, b, a],
            _ => [0; RGBA],
        }));
        above.copy_from_slice(row);
    }
    Some(Pixels {
        size: Size::new(width, height),
        rgba: Payload::new(rgba),
    })
}

/// The three samples a filter reads beside the one it packs.
struct Near {
    left: u8,
    above: u8,
    corner: u8,
}

impl Near {
    /// The neighbours of the sample `i` of `row`, `wide` samples a pixel. A
    /// neighbour past the edge of the picture reads as zero.
    fn of(row: &[u8], above: &[u8], i: usize, wide: usize) -> Self {
        let at = |line: &[u8], i: Option<usize>| i.and_then(|i| line.get(i).copied()).unwrap_or(0);
        let before = i.checked_sub(wide);
        Self {
            left: at(row, before),
            above: at(above, Some(i)),
            corner: at(above, before),
        }
    }

    /// What `filter` expects of the sample, from its neighbours.
    fn predict(&self, filter: Filter) -> u8 {
        match filter {
            Filter::Nothing => 0,
            Filter::Left => self.left,
            Filter::Above => self.above,
            Filter::Average => self.left.midpoint(self.above),
            Filter::Paeth => {
                // The neighbour nearest to `left + above - corner`, in that
                // order when two are as near.
                let [a, b, c] = [self.left, self.above, self.corner].map(i16::from);
                let aim = a + b - c;
                let [to_a, to_b, to_c] = [a, b, c].map(|v| (aim - v).abs());
                if to_a <= to_b && to_a <= to_c {
                    self.left
                } else if to_b <= to_c {
                    self.above
                } else {
                    self.corner
                }
            }
        }
    }
}

/// Append one chunk: its length, its name, its data and their CRC.
fn put_chunk(out: &mut Vec<u8>, name: [u8; 4], data: &[u8]) -> Option<()> {
    out.extend_from_slice(&u32::try_from(data.len()).ok()?.to_be_bytes());
    out.extend_from_slice(&name);
    out.extend_from_slice(data);
    // The CRC-32 PNG fixes, one bit at a time: a table would weigh more than
    // the time it saves on a thumbnail.
    let crc = name.iter().chain(data).fold(u32::MAX, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 * (crc & 1))
        })
    });
    out.extend_from_slice(&(!crc).to_be_bytes());
    Some(())
}

/// Take the next chunk of `rest`: its name and its data. Its CRC is not read.
/// The inflate checks the samples, and the document its own bytes.
fn take_chunk<'a>(rest: &mut &'a [u8]) -> Option<([u8; 4], &'a [u8])> {
    let (&len, tail) = rest.split_first_chunk::<4>()?;
    let (&name, tail) = tail.split_first_chunk::<4>()?;
    let len = usize::try_from(u32::from_be_bytes(len)).ok()?;
    let (data, tail) = tail.split_at_checked(len)?;
    let (_crc, tail) = tail.split_first_chunk::<4>()?;
    *rest = tail;
    Some((name, data))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "picture_png_tests.rs"]
mod tests;
