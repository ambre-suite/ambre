//! The attribute values of the format: names, lengths, colors, dates and the
//! page layout.

use ambre_core::{Authored, Instant, PrintLength, Pt, Rgb};
use ambre_docx::model::{
    Alignment, BreakKind, Margins, Orientation, PageSetup, VerticalPosition, WordDate,
};

use crate::read::parts::MAX_REPEAT;
use crate::xml::{Element, Ns};

/// How a style name spells a colon, the one character of a model id that an
/// `NCName` holds no room for.
pub(crate) const COLON: &str = "_3a_";

/// The id the model names a style by, from its ODF name: each `_3a_` the
/// writer spelled for a colon is a colon again.
pub(super) fn model_id(name: &str) -> String {
    name.replace(COLON, ":")
}

/// A display name of ODF with each `_xx_` escape read as its character: a
/// name may spell a space as `_20_`.
pub(super) fn decode_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(at) = rest.find('_') {
        let (before, tail) = rest.split_at(at);
        out.push_str(before);
        let decoded = tail
            .get(1..3)
            .filter(|_| tail.get(3..4) == Some("_"))
            .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            .map(char::from);
        match decoded {
            Some(ch) => {
                out.push(ch);
                rest = tail.get(4..).unwrap_or_default();
            }
            None => {
                out.push('_');
                rest = tail.get(1..).unwrap_or_default();
            }
        }
    }
    out.push_str(rest);
    out
}

pub(super) fn alignment(value: &str) -> Option<Alignment> {
    match value {
        "start" | "left" => Some(Alignment::Start),
        "center" => Some(Alignment::Center),
        "end" | "right" => Some(Alignment::End),
        "justify" => Some(Alignment::Justified),
        _ => None,
    }
}

pub(super) fn break_kind(value: &str) -> Option<BreakKind> {
    match value {
        "page" => Some(BreakKind::Page),
        "column" => Some(BreakKind::Column),
        _ => None,
    }
}

/// Whether a `fo:font-weight` is bold: `bold`, or a weight of 600 and up.
pub(super) fn is_bold(value: &str) -> bool {
    value == "bold" || value.parse::<u16>().is_ok_and(|weight| weight >= 600)
}

/// The position a `style:text-position` gives: `super`, `sub`, or a signed
/// percentage of the font's height.
pub(super) fn position(value: &str) -> VerticalPosition {
    let first = value.split_whitespace().next().unwrap_or_default();
    match first {
        "super" => VerticalPosition::Superscript,
        "sub" => VerticalPosition::Subscript,
        other => {
            let number = other.trim_end_matches('%').parse::<f32>().unwrap_or(0.0);
            if number > 0.0 {
                VerticalPosition::Superscript
            } else if number < 0.0 {
                VerticalPosition::Subscript
            } else {
                VerticalPosition::Baseline
            }
        }
    }
}

/// A length of ODF in points: a number and a unit of `pt`, `in`, `cm`,
/// `mm`, `pc` or `px`.
pub(crate) fn points(value: &str) -> Option<PrintLength<Pt>> {
    let value = value.trim();
    let at = value
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(at);
    let number: f32 = number.trim().parse().ok()?;
    let per = match unit {
        "pt" => 1.0,
        "in" => 72.0,
        "cm" => 72.0 / 2.54,
        "mm" => 72.0 / 25.4,
        "pc" => 12.0,
        "px" => 0.75,
        _ => return None,
    };
    Some(PrintLength::new(number * per)).filter(|length| length.get().is_finite())
}

pub(super) fn hex_color(value: &str) -> Option<Rgb> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok().map(Rgb::from_bits)
}

/// How many times a repeat or span attribute asks for, at least 1 and at
/// most [`MAX_REPEAT`].
pub(super) fn repeat(value: Option<&str>) -> u32 {
    value
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(1)
        .clamp(1, MAX_REPEAT)
}

/// The size, the margins and the orientation of a page layout.
pub(super) fn page_setup(properties: &Element) -> Option<PageSetup> {
    // To the twentieth of a point, as Word counts a page: a page in
    // centimetres reads as its Word twin does.
    let length = |name: &str| {
        properties
            .attr(Ns::Fo, name)
            .and_then(points)
            .map(|length| PrintLength::new((length.get() * 20.0).round() / 20.0))
    };
    Some(PageSetup {
        width: length("page-width")?,
        height: length("page-height")?,
        margins: Margins {
            top: length("margin-top").unwrap_or(PrintLength::ZERO),
            bottom: length("margin-bottom").unwrap_or(PrintLength::ZERO),
            left: length("margin-left").unwrap_or(PrintLength::ZERO),
            right: length("margin-right").unwrap_or(PrintLength::ZERO),
        },
        orientation: match properties.attr(Ns::Style, "print-orientation") {
            Some("landscape") => Orientation::Landscape,
            _ => Orientation::Portrait,
        },
    })
}

/// The date of an annotation or a change, `xsd:dateTime`. A date with no
/// zone is a wall time, as LibreOffice writes it. A zone names the instant.
pub(super) fn odf_date(text: &str) -> Option<WordDate> {
    let text = text.trim();
    let clock = text.split_once('T').map_or("", |(_, clock)| clock);
    let zone_at = clock.find(['Z', '+', '-']);
    let wall_text = match zone_at {
        Some(at) => text.get(..text.len() - clock.len() + at)?,
        None => text,
    };
    let wall: Instant<Authored> = ambre_docx::time::parse(wall_text)?;
    if zone_at.is_none() {
        return Some(WordDate::Floating(wall));
    }
    let utc = ambre_docx::time::parse(text)?;
    Some(WordDate::Zoned { utc, wall })
}
