//! The text escaping and the lengths the reader and the writer share.

use ambre_core::{Doc, Px};

/// Append `text` escaped for an attribute value or element text. A white
/// space character other than the space leaves as a character reference.
/// Neither attribute normalization nor the white space rule of a paragraph
/// collapses one. A character XML 1.0 cannot carry is dropped.
pub(crate) fn push_escaped(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'.. => out.push(ch),
            _ => {}
        }
    }
}

/// `text` escaped, as [`push_escaped`] writes it.
pub(crate) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    push_escaped(&mut out, text);
    out
}

/// The length `text` spells, such as `0.889in` or `2.258cm`, in pixels at
/// 96 dots per inch.
pub(crate) fn length_px(text: &str) -> Option<Px<Doc>> {
    let text = text.trim();
    let at = text.find(|c: char| c.is_ascii_alphabetic())?;
    let (number, unit) = text.split_at(at);
    let value: f64 = number.trim().parse().ok().filter(|v: &f64| v.is_finite())?;
    let per_unit = match unit {
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "px" => 1.0,
        _ => return None,
    };
    Some(Px::new((value * per_unit) as f32))
}

/// The length of `px` pixels as a written part spells it, in points. A
/// whole pixel is a point count of two decimals at most, read back exact.
pub(crate) fn length_pt(px: Px<Doc>) -> String {
    format!("{}pt", f64::from(px.get()) * 0.75)
}
