//! The text body of a shape: its paragraphs, its lists and its runs.

use ambre_core::cell::CellVAlign;
use ambre_core::paragraph::LIST_STEP;
use ambre_core::{
    Count, FontFamily, ListItem, ListKind, NarrowCount, OrderedStyle, ParagraphLook, PrintLength,
    Pt, RunLook, Slant, Strikethrough, TextAlign, Underline, Weight, bullet_at,
};

use super::slide::write_solid_fill;
use super::{MAX_TEXT_SIZE, MIN_TEXT_SIZE, emu};
use crate::model::TextBody;
use crate::xml::Xml;

/// The lists an item sits inside.
enum ListDepth {}

impl NarrowCount for ListDepth {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListDepth");
}

/// The text of a shape: one paragraph per line, one run per look.
pub(super) fn write_text(x: &mut Xml, text: &TextBody) {
    let inset = emu(text.inset.abs());
    let anchor = match text.anchor {
        CellVAlign::Top => "t",
        CellVAlign::Middle => "ctr",
        CellVAlign::Bottom => "b",
    };
    x.open("p:txBody", &[]);
    x.open(
        "a:bodyPr",
        &[
            ("wrap", "square"),
            ("lIns", &inset),
            ("tIns", &inset),
            ("rIns", &inset),
            ("bIns", &inset),
            ("rtlCol", "0"),
            ("anchor", anchor),
        ],
    );
    x.leaf("a:noAutofit", &[]);
    x.close("a:bodyPr");
    x.leaf("a:lstStyle", &[]);
    for line in text.text.lines() {
        x.open("a:p", &[]);
        write_paragraph(x, text, line.look);
        if line.pieces.is_empty() {
            x.leaf(
                "a:endParaRPr",
                &[("lang", "en-US"), ("sz", &size_of(text.size))],
            );
        }
        for (letters, look) in line.pieces {
            // A line separator breaks the line and stays in the paragraph.
            for (i, piece) in letters.split('\u{2028}').enumerate() {
                if i > 0 {
                    x.open("a:br", &[]);
                    write_run_look(x, text, look);
                    x.close("a:br");
                }
                if !piece.is_empty() {
                    x.open("a:r", &[]);
                    write_run_look(x, text, look);
                    x.open("a:t", &[]);
                    x.text(piece);
                    x.close("a:t");
                    x.close("a:r");
                }
            }
        }
        x.close("a:p");
    }
    x.close("p:txBody");
}

/// The alignment of a paragraph, and its marker with the room it hangs in.
fn write_paragraph(x: &mut Xml, text: &TextBody, look: ParagraphLook) {
    let align = match look.align.unwrap_or(text.align) {
        TextAlign::Left => "l",
        TextAlign::Center => "ctr",
        TextAlign::Right => "r",
        TextAlign::Justify => "just",
    };
    let Some(ListItem { kind, level }) = look.list else {
        x.leaf("a:pPr", &[("algn", align)]);
        return;
    };
    let step = text.size.get() * LIST_STEP;
    let margin = emu(PrintLength::<Pt>::new(
        step * f32::from(level.get().saturating_add(1)),
    ));
    let hang = emu(PrintLength::<Pt>::new(-step));
    let level = level.get();
    let depth = level.to_string();
    x.open(
        "a:pPr",
        &[
            ("marL", &margin),
            ("lvl", &depth),
            ("indent", &hang),
            ("algn", align),
        ],
    );
    match kind {
        ListKind::Bullet => {
            x.leaf("a:buFont", &[("typeface", "Arial")]);
            let bullet = bullet_at(Count::<ListDepth>::new(u32::from(level))).to_string();
            x.leaf("a:buChar", &[("char", &bullet)]);
        }
        ListKind::Ordered(style) => {
            let scheme = match style {
                OrderedStyle::Decimal => "arabicPeriod",
                OrderedStyle::LowerAlpha => "alphaLcPeriod",
                OrderedStyle::UpperAlpha => "alphaUcPeriod",
                OrderedStyle::LowerRoman => "romanLcPeriod",
                OrderedStyle::UpperRoman => "romanUcPeriod",
            };
            x.leaf("a:buAutoNum", &[("type", scheme)]);
        }
    }
    x.close("a:pPr");
}

/// A size as a run spells it, in hundredths of a point.
fn size_of(size: PrintLength<Pt>) -> String {
    (f64::from(size.clamp(MIN_TEXT_SIZE, MAX_TEXT_SIZE).get()) * 100.0)
        .round()
        .to_string()
}

/// The look of a run: what `look` states, and what `text` states where it is
/// silent.
fn write_run_look(x: &mut Xml, text: &TextBody, look: &RunLook) {
    let size = size_of(
        look.size
            .map_or(text.size, |size| PrintLength::<Pt>::new(size.points())),
    );
    let mut attrs = vec![("lang", "en-US"), ("sz", size.as_str())];
    if look.weight.unwrap_or(text.weight) == Weight::Bold {
        attrs.push(("b", "1"));
    }
    if look.slant.unwrap_or(text.slant) == Slant::Italic {
        attrs.push(("i", "1"));
    }
    if look.underline.unwrap_or(text.underline) == Underline::Underlined {
        attrs.push(("u", "sng"));
    }
    if look.strike.unwrap_or(text.strikethrough) == Strikethrough::Struck {
        attrs.push(("strike", "sngStrike"));
    }
    attrs.push(("dirty", "0"));
    x.open("a:rPr", &attrs);
    write_solid_fill(x, look.ink.unwrap_or(text.colour));
    let face = match &look.family {
        None => text.typeface.as_str(),
        // A run back in the face of the theme names that face.
        Some(FontFamily::Other(name)) if name.is_empty() => "+mn-lt",
        Some(family) => family.label(),
    };
    if !face.is_empty() {
        x.leaf("a:latin", &[("typeface", face)]);
    }
    x.close("a:rPr");
}
