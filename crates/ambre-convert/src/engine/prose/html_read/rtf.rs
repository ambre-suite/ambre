//! The pictures of an RTF text, in their order.
//!
//! Word copies a picture to the HTML as the address of a file on the disk,
//! which no page may read. Its RTF holds the bytes, in hexadecimal. This
//! reader finds each `\pict` group and reads nothing else of the text.

use ambre_core::{MediaBytes, Payload};

/// The groups whose pictures the text does not show. They hold the copy for an
/// old reader, the drawing of a shape and a list marker.
const ASIDE: [&str; 3] = ["nonshppict", "shprslt", "listpicture"];

/// Each picture of `rtf`, `None` for one that is neither a PNG nor a JPEG
/// file.
pub(super) fn pictures(rtf: &str) -> Vec<Option<Payload<MediaBytes>>> {
    let mut found = Vec::new();
    let mut depth = 0_usize;
    // The depth of the group being skipped.
    let mut aside: Option<usize> = None;
    // The depth of the `\pict` group being read.
    let mut pict: Option<usize> = None;
    // Its bytes, once it names a format the document stores.
    let mut bytes: Option<Vec<u8>> = None;
    // The first digit of the byte being read.
    let mut high: Option<u32> = None;
    let mut rest = rtf;
    while let Some(c) = rest.chars().next() {
        rest = rest.get(c.len_utf8()..).unwrap_or_default();
        match c {
            '{' => depth += 1,
            '}' => {
                if pict.take_if(|at| *at == depth).is_some() {
                    found.push(bytes.take().map(Payload::new));
                    high = None;
                }
                aside.take_if(|at| *at == depth);
                depth = depth.saturating_sub(1);
            }
            '\\' => {
                let end = rest
                    .find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(rest.len());
                let (word, after) = rest.split_at_checked(end).unwrap_or(("", ""));
                if word.is_empty() {
                    // An escaped character: a brace here opens no group.
                    let escaped = after.chars().next().map_or(0, char::len_utf8);
                    rest = after.get(escaped..).unwrap_or_default();
                    continue;
                }
                rest = after.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-');
                match word {
                    "pict" if aside.is_none() && pict.is_none() => pict = Some(depth),
                    "pngblip" | "jpegblip" if pict.is_some() => bytes = Some(Vec::new()),
                    _ if ASIDE.contains(&word) && aside.is_none() => aside = Some(depth),
                    _ => {}
                }
            }
            _ => {
                if pict == Some(depth)
                    && let Some(bytes) = &mut bytes
                    && let Some(digit) = c.to_digit(16)
                {
                    match high.take() {
                        Some(high) => bytes.extend(u8::try_from(high * 16 + digit).ok()),
                        None => high = Some(digit),
                    }
                }
            }
        }
    }
    found
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "rtf_tests.rs"]
mod tests;
