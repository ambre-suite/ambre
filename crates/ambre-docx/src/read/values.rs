//! The attribute values of the format: ids, alignments, lengths, colors and
//! the page setup.

use ambre_core::{Bounded, PrintLength, Pt, Rgb};

use crate::model::{Alignment, HeadingDepth, Margins, Orientation, PageSetup, ParagraphRole};
use crate::xml::{Element, Ns};

/// The EMUs in one point: a DrawingML length is in English Metric Units.
const EMU_PER_PT: f32 = 12_700.0;

/// The twips in one point: a WordprocessingML length is in twentieths of a
/// point.
const TWIPS_PER_PT: f32 = 20.0;

/// The children of `parent` named `name`, through the content controls and
/// the custom XML a table wraps its rows and its cells in.
pub(super) fn unwrap_content<'e>(parent: &'e Element, name: &str) -> Vec<&'e Element> {
    let mut out = Vec::new();
    let mut stack: Vec<&Element> = parent.elements().collect();
    stack.reverse();
    while let Some(element) = stack.pop() {
        if element.is(Ns::W, name) {
            out.push(element);
        } else if element.is(Ns::W, "sdt") {
            if let Some(content) = element.child(Ns::W, "sdtContent") {
                stack.extend(content.elements().collect::<Vec<_>>().into_iter().rev());
            }
        } else if element.is(Ns::W, "customXml") {
            stack.extend(element.elements().collect::<Vec<_>>().into_iter().rev());
        }
    }
    out
}

/// The branch of a markup compatibility block the reader takes: the
/// fallback, which needs no extension, or else the first choice.
pub(super) fn alternate(element: &Element) -> Option<&Element> {
    element
        .child(Ns::Mc, "Fallback")
        .or_else(|| element.child(Ns::Mc, "Choice"))
}

/// A decimal id the file spells. A negative id names a separator note,
/// which no call names.
pub(super) fn decimal_id(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

pub(super) fn heading_from_outline(level: u8) -> Option<ParagraphRole> {
    // Outline level 9 is body text.
    Bounded::<HeadingDepth>::new(level.checked_add(1)?).map(ParagraphRole::Heading)
}

pub(super) fn alignment(value: &str) -> Option<Alignment> {
    match value {
        "left" | "start" => Some(Alignment::Start),
        "center" => Some(Alignment::Center),
        "right" | "end" => Some(Alignment::End),
        "both" | "distribute" | "mediumKashida" | "highKashida" | "lowKashida"
        | "thaiDistribute" => Some(Alignment::Justified),
        _ => None,
    }
}

/// A WordprocessingML on-off value: absent, `1`, `true` and `on` are on.
pub(super) fn on_off(value: Option<&str>) -> bool {
    !matches!(value, Some("0" | "false" | "off" | "none"))
}

pub(super) fn twips(value: Option<&str>) -> Option<PrintLength<Pt>> {
    let twips: i64 = value?.trim().parse().ok()?;
    // A twip count fits an f32 exactly up to 2^24, past any page.
    #[expect(clippy::cast_precision_loss, reason = "a twip count of a page fits")]
    Some(PrintLength::new(twips as f32 / TWIPS_PER_PT))
}

pub(super) fn emu(value: i64) -> PrintLength<Pt> {
    #[expect(clippy::cast_precision_loss, reason = "a picture's EMU count fits")]
    PrintLength::new(value as f32 / EMU_PER_PT)
}

pub(super) fn hex_color(value: &str) -> Option<Rgb> {
    if value.len() != 6 {
        return None;
    }
    u32::from_str_radix(value, 16).ok().map(Rgb::from_bits)
}

/// The colour of a named highlight, `ST_HighlightColor`.
pub(super) fn highlight(value: &str) -> Option<Rgb> {
    let bits = match value {
        "black" => 0x00_0000,
        "blue" => 0x00_00FF,
        "cyan" => 0x00_FFFF,
        "green" => 0x00_FF00,
        "magenta" => 0xFF_00FF,
        "red" => 0xFF_0000,
        "yellow" => 0xFF_FF00,
        "white" => 0xFF_FFFF,
        "darkBlue" => 0x00_0080,
        "darkCyan" => 0x00_8080,
        "darkGreen" => 0x00_8000,
        "darkMagenta" => 0x80_0080,
        "darkRed" => 0x80_0000,
        "darkYellow" => 0x80_8000,
        "darkGray" => 0x80_8080,
        "lightGray" => 0xC0_C0C0,
        _ => return None,
    };
    Some(Rgb::from_bits(bits))
}

pub(super) fn page_setup(section: &Element) -> Option<PageSetup> {
    let size = section.child(Ns::W, "pgSz")?;
    let margins = section.child(Ns::W, "pgMar");
    let margin = |name: &str| {
        margins
            .and_then(|m| twips(m.w_attr(name)))
            .unwrap_or(PrintLength::ZERO)
    };
    Some(PageSetup {
        width: twips(size.w_attr("w")).unwrap_or(PrintLength::ZERO),
        height: twips(size.w_attr("h")).unwrap_or(PrintLength::ZERO),
        margins: Margins {
            top: margin("top"),
            bottom: margin("bottom"),
            left: margin("left"),
            right: margin("right"),
        },
        orientation: match size.w_attr("orient") {
            Some("landscape") => Orientation::Landscape,
            _ => Orientation::Portrait,
        },
    })
}
