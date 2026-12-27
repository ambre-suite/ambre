// ambre-trame/src/logic/packing.rs
// Style helpers for the Logic thread (`trame-cell-styles`): merging a toolbar
// `StylePatch` into a cell's `CellStyle`, and rendering a numeric value per its
// number format. The CRDT no longer packs style into an i64 bit-mask. A cell's
// whole style is one atomic `cellstyle_{sheet}` register (see `schema.rs` /
// `styles.rs`), so `CellStyle` is stored serde-encoded verbatim.

use super::*;
use ambre_client_core::{Decimal, DecimalPlace, Grouping, NumberForms};
use ambre_core::index::{Delta, Len};
use ambre_core::{Instant, SheetDateTime};

/// The computed `text` of a cell through its number format, in `forms`. A
/// currency with no code of its own takes `currency`, which nothing else
/// reads.
pub(crate) fn shown_text(
    text: String,
    style: &CellStyle,
    forms: &NumberForms,
    currency: impl FnOnce() -> &'static str,
) -> String {
    match style.format {
        CellFormat::Text => text,
        CellFormat::General => forms.localize(&text, Grouping::Ungrouped),
        _ => match crate::logic::formula::types::finite_number(&text) {
            Some(value) => {
                let currency = match (&style.format, &style.currency) {
                    (CellFormat::Currency, Some(code)) => {
                        ambre_client_core::currency_symbol_of(code)
                    }
                    (CellFormat::Currency, None) => currency(),
                    _ => "",
                };
                format_number(value, style, forms, currency)
            }
            None => text,
        },
    }
}

/// Merge a [`StylePatch`] into a [`CellStyle`] in place: each `Some` field of the
/// patch overwrites the style; `None` leaves it. Bold/italic are not part of
/// [`CellStyle`] (they live in their own sets), so they are ignored here.
pub(crate) fn apply_patch_to_style(s: &mut CellStyle, p: &StylePatch) {
    if let Some(u) = p.underline {
        s.underline = u;
    }
    if let Some(st) = p.strikethrough {
        s.strikethrough = st;
    }
    if let Some(a) = p.h_align {
        s.h_align = a;
    }
    if let Some(a) = p.v_align {
        s.v_align = a;
    }
    if let Some(w) = p.wrap {
        s.wrap = w;
    }
    if let Some(fg) = p.fg {
        s.fg = fg;
    }
    if let Some(bg) = p.bg {
        s.bg = bg;
    }
    if let Some(font) = &p.font {
        s.font = font.clone();
    }
    if let Some(size) = p.size {
        s.size = size;
    }
    if let Some(f) = &p.format {
        s.format = f.clone();
    }
    if let Some(d) = p.decimals {
        s.decimals = d;
    }
    if let Some(step) = p.decimals_step
        && let Some(default) = s.format.default_decimals()
    {
        let current = s.decimals.unwrap_or(default);
        s.decimals = Some(step.apply_to(current));
    }
    // A family that never groups is left alone, as a step leaves a family
    // with no decimals.
    if let Some(grouping) = p.grouping
        && s.format.has_grouping()
    {
        s.grouping = Some(grouping);
    }
    // `p.border` (the selection-level edit: preset + stroke style + colour) is
    // resolved into per-cell edges by `set_cell_style`, which has the selection
    // geometry; not handled here.
}

/// Turn a `General` cell to `Number` before a decimal step or a grouping
/// applies, with the decimals its value shows (`TRAME-332`). `shown` is the
/// computed text of the cell, `None` when it is no number. A patch that names
/// a family, or a cell in another family, is left alone.
///
/// Excel and LibreOffice do the same: a reader who asks for one more place
/// on `3.14159` expects `3.141590`, never `3.14` from the Number default.
pub(crate) fn promote_general(s: &mut CellStyle, p: &StylePatch, shown: Option<&str>) {
    let asks = p.decimals_step.is_some() || p.grouping.is_some();
    if s.format != CellFormat::General || p.format.is_some() || !asks {
        return;
    }
    let Some(text) = shown else {
        return;
    };
    s.format = CellFormat::Number;
    s.decimals = Some(shown_decimals(text));
}

/// The decimal places a canonical number text shows: the digits after its
/// point, before any exponent, at most fifteen.
pub(crate) fn shown_decimals(text: &str) -> Bounded<Decimals> {
    let mantissa = text.split(['e', 'E']).next().unwrap_or(text);
    let places = mantissa
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len());
    Bounded::new(u8::try_from(places).unwrap_or(u8::MAX)).unwrap_or(Bounded::MAX)
}

/// Format a numeric `value` per the number format of `style`: its family, its
/// decimal count and its grouping. Non-numeric cells keep their text (handled
/// by the caller); this is the numeric branch. The group mark is the one of
/// `forms`, never one the style holds (`TRAME-329`). `currency` is the symbol
/// of the workbook's locale, never of the reader's (`TRAME-337`).
pub(crate) fn format_number(
    value: f64,
    style: &CellStyle,
    forms: &NumberForms,
    currency: &str,
) -> String {
    let fmt = &style.format;
    let grouping = style.shown_grouping().unwrap_or(Grouping::Ungrouped);
    // Only the four numeric families read the count, and each has a default.
    let places = style
        .decimals
        .or_else(|| fmt.default_decimals())
        .map_or(Len::ZERO, |count| {
            Len::<DecimalPlace>::new(u32::from(count.get()))
        });
    let number = Decimal::new(value);
    // Each family writes the canonical digits, and the forms place the marks
    // (`TRAME-110`). The neutral forms leave them as written.
    let marked = |text: String, grouping| forms.localize(&text, grouping);
    match fmt {
        CellFormat::Number => marked(number.fixed(Delta::ZERO, places), grouping),
        // The workbook's locale names the currency, and the reader's forms
        // place it: two readers of one cell read one currency (`TRAME-337`).
        CellFormat::Currency => forms.currency(
            &marked(number.fixed(Delta::ZERO, places), grouping),
            currency,
        ),
        CellFormat::Percent => marked(number.fixed(Delta::new(2), places), grouping) + "%",
        CellFormat::Scientific => marked(number.scientific(places), Grouping::Ungrouped),
        CellFormat::Fraction => {
            // Simple proper-fraction rendering over a /16 denominator (MVP).
            // Round the whole value to sixteenths in one step. A fraction that
            // rounds up to 16/16 then carries into the integer part, instead of
            // being printed as such.
            let sixteenths = (value * 16.0).round() as i64;
            let whole = sixteenths / 16;
            let frac = (sixteenths % 16).abs();
            if frac == 0 {
                whole.to_string()
            } else if whole == 0 {
                // A zero integer part cannot carry the sign of a negative value,
                // so the fraction has to: "-8/16", not "8/16".
                let sign = if sixteenths < 0 { "-" } else { "" };
                format!("{sign}{frac}/16")
            } else {
                format!("{whole} {frac}/16")
            }
        }
        CellFormat::Date => {
            super::number_format::format_date(Instant::<SheetDateTime>::new(value), forms)
        }
        CellFormat::Time => super::number_format::format_time(Instant::<SheetDateTime>::new(value)),
        CellFormat::Custom(pattern) => super::number_format::format_custom(value, pattern, forms),
        // General and Text leave the value untouched.
        CellFormat::General | CellFormat::Text => format!("{value}"),
    }
}

// Column-label conversion lives in the crate-level `columns` module. The
// tests of this module read it through here.
#[cfg(test)]
pub(crate) use crate::logic::document::columns::col_to_alpha;

/// The unit tests of the packing module.
#[cfg(test)]
#[path = "packing_tests.rs"]
mod tests;
