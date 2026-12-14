//! The values both readers share: rectangles, lengths, opacities, colors and
//! the plain text of a rich one.

use ambre_core::{Board, Bounded, FontSize, Opacity, Px, Rgb};

use crate::boards::BoardRect;
use crate::engine::json::Json;

/// A Figma `absoluteBoundingBox`, or the empty box when it is absent.
pub(super) fn rect(value: Option<&Json<'_>>) -> BoardRect {
    let side = |key: &str| length(value.and_then(|v| v.get(key))).unwrap_or(Px::ZERO);
    BoardRect {
        left: side("x"),
        top: side("y"),
        width: side("width"),
        height: side("height"),
    }
}

/// A length in board units: a number, or a string that spells one, as Miro
/// writes a border width. A value that is no finite number reads as absent.
pub(super) fn length(value: Option<&Json<'_>>) -> Option<Px<Board>> {
    let number = match value? {
        Json::Number(n) => Some(*n),
        Json::Text(s) => s.trim().parse().ok(),
        _ => None,
    }?;
    number.is_finite().then(|| Px::new(number))
}

/// A font size in points, read as [`length`] reads a length.
pub(super) fn points(value: Option<&Json<'_>>) -> Option<FontSize> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a font size past f32 reads as the cap of FontSize"
    )]
    length(value).and_then(|px| FontSize::new(px.get() as f32))
}

/// An opacity from 0 to 1, opaque when absent, clamped into the range.
pub(super) fn opacity(value: Option<&Json<'_>>) -> Bounded<Opacity> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the clamp keeps the value between 0 and 1"
    )]
    length(value).map_or(Bounded::<Opacity>::OPAQUE, |px| {
        Bounded::<Opacity>::clamped(px.get() as f32)
    })
}

/// A Figma colour, channels from 0 to 1. A missing channel reads as 0.
pub(super) fn unit_color(value: Option<&Json<'_>>) -> Rgb {
    let channel = |key: &str| {
        let unit = value
            .and_then(|v| v.get(key))
            .and_then(Json::as_f64)
            .filter(|c| c.is_finite())
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the clamp keeps the channel between 0 and 255"
        )]
        let byte = (unit * 255.0).round() as u8;
        byte
    };
    Rgb::from_channels(channel("r"), channel("g"), channel("b"))
}

/// A `#rrggbb` or `#rgb` colour. `transparent` and any other word read as
/// no colour.
pub(super) fn hex_color(value: Option<&Json<'_>>) -> Option<Rgb> {
    let hex = value.and_then(Json::as_str)?.trim().strip_prefix('#')?;
    let digits: Vec<u8> = hex
        .chars()
        .map(|c| c.to_digit(16).and_then(|d| u8::try_from(d).ok()))
        .collect::<Option<_>>()?;
    match *digits.as_slice() {
        [r, g, b] => Some(Rgb::from_channels(r * 17, g * 17, b * 17)),
        [r1, r2, g1, g2, b1, b2] => {
            Some(Rgb::from_channels(r1 * 16 + r2, g1 * 16 + g2, b1 * 16 + b2))
        }
        _ => None,
    }
}

/// The plain text of the HTML Miro writes in a content field. A paragraph,
/// a list item and a break end a line; every other tag is dropped and an
/// entity reads as its character.
pub(super) fn plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(c) = rest.chars().next() {
        match c {
            '<' => {
                let end = rest.find('>').map_or(rest.len(), |e| e + 1);
                let tag = rest.get(1..end.saturating_sub(1)).unwrap_or_default();
                let name: String = tag
                    .trim_start_matches('/')
                    .chars()
                    .take_while(char::is_ascii_alphanumeric)
                    .collect::<String>()
                    .to_ascii_lowercase();
                let closes = tag.starts_with('/');
                let breaks =
                    name == "br" || (closes && matches!(name.as_str(), "p" | "li" | "div"));
                if breaks && !out.is_empty() {
                    out.push('\n');
                }
                rest = rest.get(end..).unwrap_or_default();
            }
            '&' => {
                let end = rest.find(';').filter(|e| *e <= 8);
                let decoded = end
                    .and_then(|e| rest.get(1..e))
                    .and_then(|name| match name {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" | "#39" => Some('\''),
                        "nbsp" => Some(' '),
                        _ => None,
                    });
                match (decoded, end) {
                    (Some(ch), Some(e)) => {
                        out.push(ch);
                        rest = rest.get(e + 1..).unwrap_or_default();
                    }
                    _ => {
                        out.push('&');
                        rest = rest.get(1..).unwrap_or_default();
                    }
                }
            }
            _ => {
                out.push(c);
                rest = rest.get(c.len_utf8()..).unwrap_or_default();
            }
        }
    }
    out.trim_end_matches('\n').to_owned()
}

/// Whether the HTML styles a run apart from the rest. A bold word, an italic
/// word, a link, an underline, a strike and a span each count.
pub(super) fn has_inline_markup(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    [
        "<strong", "<b>", "<em", "<i>", "<u>", "<s>", "<a ", "<span", "<code",
    ]
    .iter()
    .any(|tag| lower.contains(tag))
}
