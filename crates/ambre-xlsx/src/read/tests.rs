use ambre_core::{Count, Instant, Px, Validated};

use super::*;
use crate::model::{CellStyle, Content, Sheet};
use crate::read::layout::column_width_px;
use crate::read::package::dedupe_styles;
use crate::read::sheet::{DateSystem, Room, SheetContext, SheetError, read_sheet};
use crate::read::strings::read_shared_strings;
use crate::{MAX_CELLS, MAX_TEXT_BYTES, Report};

#[test]
fn a_sheet_past_its_room_is_refused_before_the_next_cell() {
    let xml = b"<worksheet><sheetData><row r=\"1\"><c r=\"A1\"><v>1</v></c>\
        <c r=\"B1\"><v>2</v></c><c r=\"C1\"><v>3</v></c></row></sheetData></worksheet>";
    let context = SheetContext {
        strings: &[],
        xf_to_style: &[],
        styles: &[],
        dates: DateSystem::From1900,
    };
    let name = Validated::<crate::model::SheetName>::parse("S".to_owned());
    let Ok(name) = name else {
        panic!("a sheet name");
    };
    let mut sheet = Sheet::named(name);
    let mut report = Report::default();
    let room = |cells| Room {
        cells: Count::new(cells),
        text: MAX_TEXT_BYTES,
    };
    let read = read_sheet(xml, &context, room(2), &mut sheet, &mut report);
    assert!(matches!(read, Err(SheetError::TooManyCells)));
    let mut sheet = Sheet::named(sheet.name.clone());
    let read = read_sheet(xml, &context, room(3), &mut sheet, &mut report);
    assert!(read.is_ok());
    assert_eq!(sheet.cells.len(), 3);
}

#[test]
fn an_iso_date_reads_as_its_1900_serial() {
    assert_eq!(
        iso_to_serial("1970-01-01").map(Instant::get),
        Some(25_569.0)
    );
    assert_eq!(
        iso_to_serial("2024-03-01T12:00:00").map(Instant::get),
        Some(45_352.5)
    );
    assert_eq!(iso_to_serial("1900-01-01").map(Instant::get), Some(1.0));
    assert_eq!(iso_to_serial("2024-13-01"), None);
    // `W306`: a year near the top of the width reads as no date, in a
    // debug build as in a release one.
    assert_eq!(iso_to_serial("9223372036854775807-07-01"), None);
    assert_eq!(iso_to_serial("-9223372036854775808-01-01"), None);
}

/// The room of a workbook that read nothing yet.
const WHOLE: Room = Room {
    cells: MAX_CELLS,
    text: MAX_TEXT_BYTES,
};

fn sheet_context() -> SheetContext<'static> {
    SheetContext {
        strings: &[],
        xf_to_style: &[],
        styles: &[],
        dates: DateSystem::From1900,
    }
}

fn empty_sheet() -> Sheet {
    let Ok(name) = Validated::<crate::model::SheetName>::parse("S".to_owned()) else {
        panic!("a sheet name");
    };
    Sheet::named(name)
}

/// `P53`: one shared string named by many cells is copied into each.
/// The sheet is refused once the copies pass the text room, before the
/// next cell is read.
#[test]
fn a_shared_string_copied_past_the_text_room_is_refused() {
    let strings = vec!["x".repeat(1_000)];
    let context = SheetContext {
        strings: &strings,
        xf_to_style: &[],
        styles: &[],
        dates: DateSystem::From1900,
    };
    let rows: String = (1..=20)
        .map(|r| format!("<row r=\"{r}\"><c r=\"A{r}\" t=\"s\"><v>0</v></c></row>"))
        .collect();
    let xml = format!("<worksheet><sheetData>{rows}</sheetData></worksheet>");
    let mut report = Report::default();
    let mut sheet = empty_sheet();
    let tight = Room {
        cells: MAX_CELLS,
        text: Count::new(10_000),
    };
    let read = read_sheet(xml.as_bytes(), &context, tight, &mut sheet, &mut report);
    assert!(matches!(read, Err(SheetError::TooMuchText)));
    assert!(sheet.cells.len() <= 11);
    let mut sheet = empty_sheet();
    let read = read_sheet(xml.as_bytes(), &context, WHOLE, &mut sheet, &mut report);
    assert!(read.is_ok());
    assert_eq!(sheet.cells.len(), 20);
}

/// `W307`: a worksheet that declares a document type is refused, as the
/// four other codecs refuse it.
#[test]
fn a_sheet_that_declares_a_document_type_is_refused() {
    let xml = b"<?xml version='1.0'?><!DOCTYPE w [<!ENTITY e 'x'>]>\
        <worksheet><sheetData/></worksheet>";
    let mut sheet = empty_sheet();
    let mut report = Report::default();
    let read = read_sheet(xml, &sheet_context(), WHOLE, &mut sheet, &mut report);
    assert!(matches!(read, Err(SheetError::Xml(_))));
}

/// `W307` and `W72`: a shared-string part that declares a document type
/// is refused, and so is one of more empty items than the node bound.
#[test]
fn a_hostile_shared_string_part_is_refused() {
    let mut report = Report::default();
    let typed = b"<!DOCTYPE s [<!ENTITY e 'x'>]><sst><si><t>a</t></si></sst>";
    assert!(read_shared_strings(typed, &mut report).is_err());
    let past = usize::try_from(ambre_opc::MAX_TREE_NODES.get()).expect("fits") + 1;
    let wide = format!("<sst>{}</sst>", "<si/>".repeat(past));
    assert!(read_shared_strings(wide.as_bytes(), &mut report).is_err());
}

/// `W305`: a shared formula master past the formula cap is never
/// stored, so a cell that names it lexes nothing and stays a value.
#[test]
fn a_shared_master_past_the_formula_cap_is_never_stored() {
    let master = "1+".repeat(5_000) + "1";
    let xml = format!(
        "<worksheet><sheetData><row r=\"1\">\
         <c r=\"A1\"><f t=\"shared\" si=\"0\" ref=\"A1:A2\">{master}</f><v>1</v></c>\
         <c r=\"A2\"><f t=\"shared\" si=\"0\"/><v>2</v></c>\
         </row></sheetData></worksheet>"
    );
    let mut sheet = empty_sheet();
    let mut report = Report::default();
    let read = read_sheet(
        xml.as_bytes(),
        &sheet_context(),
        WHOLE,
        &mut sheet,
        &mut report,
    );
    assert!(read.is_ok());
    assert!(
        sheet
            .cells
            .iter()
            .all(|cell| matches!(cell.content, Content::Value(_)))
    );
}

/// `W305`: many distinct styles and their twins dedupe by a lookup, each
/// twin to the style it equals.
#[test]
fn many_styles_dedupe_to_their_first_twin() {
    let count = 20_000;
    let styles: Vec<CellStyle> = (0..count)
        .map(|at| CellStyle {
            fg: Some(ambre_core::Rgb::from_channels(
                u8::try_from(at % 256).expect("fits"),
                u8::try_from(at / 256 % 256).expect("fits"),
                0,
            )),
            ..CellStyle::default()
        })
        .collect();
    let twice: Vec<CellStyle> = styles.iter().chain(styles.iter()).cloned().collect();
    let (distinct, ids) = dedupe_styles(twice);
    assert_eq!(distinct.len(), count);
    assert_eq!(ids.get(..count), ids.get(count..));
}

#[test]
fn a_whole_pixel_width_survives_the_round_trip_through_digit_widths() {
    for px in [0.0f32, 5.0, 64.0, 100.0, 255.0, 1000.0] {
        let back = column_width_px(&column_width_attr(Px::new(px)));
        assert_eq!(back.map(Px::get), Some(px));
    }
    // The default Excel column, 8.43 digits of text, stores 9.140625
    // with its padding and draws 64 pixels wide.
    assert_eq!(column_width_px("9.140625").map(Px::get), Some(64.0));
    assert_eq!(column_width_px("-1"), None);
}
