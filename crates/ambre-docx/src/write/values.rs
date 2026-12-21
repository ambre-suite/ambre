//! The section properties and the values the format spells: initials, ids,
//! colors and lengths.

use ambre_core::{FontSize, PrintLength, Pt, Rgb};

use crate::model::{Orientation, PageSetup};
use crate::opc::RelId;
use crate::xml::XmlWriter;

/// The EMUs in one point.
const EMU_PER_PT: f32 = 12_700.0;

/// The twips in one point.
const TWIPS_PER_PT: f32 = 20.0;

/// The final section: its bands, its page size and its margins.
pub(super) fn section(
    xml: &mut XmlWriter,
    page: Option<&PageSetup>,
    (header, footer): (Option<&RelId>, Option<&RelId>),
    (header_height, footer_height): (Option<PrintLength<Pt>>, Option<PrintLength<Pt>>),
) {
    if page.is_none() && header.is_none() && footer.is_none() {
        return;
    }
    xml.open("w:sectPr", &[]);
    if let Some(id) = header {
        xml.empty(
            "w:headerReference",
            &[("w:type", "default"), ("r:id", id.as_str())],
        );
    }
    if let Some(id) = footer {
        xml.empty(
            "w:footerReference",
            &[("w:type", "default"), ("r:id", id.as_str())],
        );
    }
    if let Some(page) = page {
        let mut size = vec![("w:w", twips(page.width)), ("w:h", twips(page.height))];
        if page.orientation == Orientation::Landscape {
            size.push(("w:orient", "landscape".to_owned()));
        }
        let size: Vec<(&str, &str)> = size.iter().map(|(k, v)| (*k, v.as_str())).collect();
        xml.empty("w:pgSz", &size);
        let margins = [
            ("w:top", twips(page.margins.top)),
            ("w:right", twips(page.margins.right)),
            ("w:bottom", twips(page.margins.bottom)),
            ("w:left", twips(page.margins.left)),
            ("w:header", distance(page.margins.top, header_height)),
            ("w:footer", distance(page.margins.bottom, footer_height)),
            ("w:gutter", "0".to_owned()),
        ];
        let margins: Vec<(&str, &str)> = margins.iter().map(|(k, v)| (*k, v.as_str())).collect();
        xml.empty("w:pgMar", &margins);
    }
    xml.close("w:sectPr");
}

/// The initials Word shows on a comment: the first letter of each word of
/// the author's name.
pub(super) fn initials(author: &str) -> String {
    author
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .collect()
}

/// A paragraph id, `ST_LongHexNumber`, below `0x80000000` as Word requires.
pub(super) fn paragraph_id(number: u32) -> String {
    format!("{:08X}", number & 0x7FFF_FFFF)
}

pub(super) fn hex(color: Rgb) -> String {
    format!("{:06X}", color.bits())
}

pub(super) fn twips(length: PrintLength<Pt>) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a page length in twips fits an i64"
    )]
    let twips = (length.get() * TWIPS_PER_PT).round() as i64;
    twips.to_string()
}

pub(super) fn emu(length: PrintLength<Pt>) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a picture's EMU count fits an i64"
    )]
    let emu = (length.get() * EMU_PER_PT).round() as i64;
    emu.max(0).to_string()
}

pub(super) fn half_points(size: FontSize) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a font size in half points fits"
    )]
    let half = (size.points() * 2.0).round() as i64;
    half.to_string()
}

/// The distance of a band from the edge of the paper. It is Word's 708
/// twips, or less when the band would reach past its margin. It rounds down
/// to the twip (`ambre-spec-prose-import-export.md section 3`).
fn distance(margin: PrintLength<Pt>, height: Option<PrintLength<Pt>>) -> String {
    let room = height.map_or(f32::INFINITY, |height| (margin - height).get());
    let points = (708.0 / TWIPS_PER_PT).min(room).max(0.0);
    ((points * TWIPS_PER_PT).floor() as u32).to_string()
}
