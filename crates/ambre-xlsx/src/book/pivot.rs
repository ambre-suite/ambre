//! The pivot tables of a sheet, taken off the cells that show them.
//!
//! A table that lives on shows its figures itself, over what the cells of the
//! sheet hold. A figure left in a cell would stand in its way.

use std::collections::HashMap;

use ambre_core::Payload;
use ambre_core::index::Pos;
use ambre_core::{Weight, Wrapping};

use super::map::style_bytes;
use super::{BookCell, BookContent, BookPivot, StyleBytes, TrameFormat, TrameStyle};
use crate::cellref::CellRef;
use crate::model::{HAlign, Sheet, StyleId};
use crate::pivot::{Added, FilePivot, PivotOrigin};

/// Take the figures of the tables of `sheet` off `cells`. A cell the user gave
/// a style of its own stays with that style alone, which joins `styles`.
pub(super) fn lift(
    sheet: &Sheet,
    cells: &mut Vec<BookCell>,
    styles: &mut Vec<Payload<StyleBytes>>,
) -> Vec<BookPivot> {
    if sheet.pivots.is_empty() {
        return Vec::new();
    }
    // The place of each style by its bytes, so a table of many styled cells
    // costs no scan of the list per cell.
    let mut places: HashMap<Vec<u8>, usize> = HashMap::new();
    for (place, held) in styles.iter().enumerate() {
        places.entry(held.as_bytes().to_vec()).or_insert(place);
    }
    let lifted = |pivot: &FilePivot| {
        let (figures, others) = std::mem::take(cells)
            .into_iter()
            .partition(|cell| pivot.shown.contains(cell.at));
        *cells = others;
        let mut own = own_styles(pivot, &figures, styles, &mut places);
        cells.append(&mut own);
        BookPivot {
            pivot: pivot.clone(),
            figures,
        }
    };
    let pivots = sheet.pivots.iter().map(lifted).collect();
    cells.sort_by_key(|cell| cell.at);
    pivots
}

/// The cells under `pivot` that keep a style. Another program marks none, so
/// each style of its table stays.
fn own_styles(
    pivot: &FilePivot,
    figures: &[BookCell],
    styles: &mut Vec<Payload<StyleBytes>>,
    places: &mut HashMap<Vec<u8>, usize>,
) -> Vec<BookCell> {
    let styled = figures.iter().filter(|cell| cell.style != StyleId::DEFAULT);
    let bare = |cell: &BookCell, style| BookCell {
        at: cell.at,
        content: BookContent::Literal(String::new()),
        style,
    };
    let marked: HashMap<CellRef, &[Added]> = pivot
        .styled
        .iter()
        .map(|own| (own.at, own.added.as_slice()))
        .collect();
    match pivot.origin {
        PivotOrigin::Elsewhere => styled.map(|cell| bare(cell, cell.style)).collect(),
        PivotOrigin::Ambre => styled
            .filter_map(|cell| {
                let own = marked.get(&cell.at)?;
                let held = styles.get(cell.style.slot().to_usize())?;
                let mut style: TrameStyle = postcard::from_bytes(held.as_bytes()).ok()?;
                for added in *own {
                    take_off(&mut style, *added);
                }
                Some(bare(cell, slot_of(styles, places, style_bytes(&style))))
            })
            .collect(),
    }
}

/// The place of `bytes` in `styles`, added when it is new.
fn slot_of(
    styles: &mut Vec<Payload<StyleBytes>>,
    places: &mut HashMap<Vec<u8>, usize>,
    bytes: Payload<StyleBytes>,
) -> StyleId {
    let place = *places.entry(bytes.as_bytes().to_vec()).or_insert_with(|| {
        styles.push(bytes);
        styles.len() - 1
    });
    StyleId::at(Pos::from_usize(place))
}

/// Take what the table added off the style of a cell.
fn take_off(style: &mut TrameStyle, added: Added) {
    match added {
        Added::Bold => style.bold = Weight::Regular,
        Added::Fill => style.style.bg = None,
        Added::Format => {
            style.style.format = TrameFormat::General;
            style.style.decimals = None;
            style.style.grouping = None;
            style.style.currency = None;
        }
        Added::Align => style.style.h_align = HAlign::Auto,
        Added::Wrap => style.style.wrap = Wrapping::Overflow,
        Added::Line => style.style.borders.top = None,
    }
}
