use ambre_core::{Count, Instant, Px, Validated};

use super::*;
use crate::model::{CellStyle, Content, Sheet};
use crate::opc::PartName;
use crate::read::layout::column_width_px;
use crate::read::package::dedupe_styles;
use crate::read::sheet::{DateSystem, Room, SheetContext, SheetError, read_sheet};
use crate::read::strings::read_shared_strings;
use crate::report::{Outcome, XlsxConstruct};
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
        dxfs: &[],
        palette: palette(),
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
        dxfs: &[],
        palette: palette(),
    }
}

/// The palette of a workbook that names no colour.
fn palette() -> &'static crate::styles::Palette {
    static PALETTE: std::sync::OnceLock<crate::styles::Palette> = std::sync::OnceLock::new();
    PALETTE.get_or_init(|| crate::styles::Palette::new(crate::styles::Theme::default(), None))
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
        dxfs: &[],
        palette: palette(),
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

/// An xlsx package of one sheet, its worksheet part `sheet`, whose part
/// relates each of `links` as an external hyperlink, `rId1` first.
fn package_with_links(
    sheet: &str,
    links: &[&str],
) -> ambre_core::Payload<ambre_client_core::FileBytes> {
    use crate::opc::{PackageWriter, RelKind, RelTarget, root};
    let part = |name: &str| PartName::new(name).expect("a part name");
    let (main, sheet_part) = (part("xl/workbook.xml"), part("xl/worksheets/sheet1.xml"));
    let ns = "http://schemas.openxmlformats.org";
    let mut writer = PackageWriter::new();
    writer.relate(
        &root(),
        RelKind::OFFICE_DOCUMENT,
        RelTarget::Part(main.clone()),
    );
    let workbook = format!(
        "<workbook xmlns=\"{ns}/spreadsheetml/2006/main\" \
         xmlns:r=\"{ns}/officeDocument/2006/relationships\">\
         <sheets><sheet name=\"S\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>"
    );
    writer.part(
        main.clone(),
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"),
        ambre_core::Payload::new(workbook.into_bytes()),
    );
    writer.relate(
        &main,
        RelKind::new(
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet",
        ),
        RelTarget::Part(sheet_part.clone()),
    );
    writer.part(
        sheet_part.clone(),
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"),
        ambre_core::Payload::new(sheet.as_bytes().to_vec()),
    );
    for address in links {
        writer.relate(
            &sheet_part,
            RelKind::new(
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink",
            ),
            RelTarget::External((*address).to_owned()),
        );
    }
    writer.finish().expect("the archive").into_role()
}

/// A hyperlink reads its address from the relationship it names, onto its
/// cell, apart from the cell's text. A link
/// over a range lands on its top-left cell, approximated. A link to a place
/// inside the workbook, one whose relationship is missing, and a second
/// link on one cell are dropped and reported.
#[test]
fn an_excel_hyperlink_reads_its_address_onto_its_cell() {
    let sheet = "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
        xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
        <sheetData><row r=\"2\"><c r=\"B2\" t=\"inlineStr\"><is><t>Report</t></is></c></row></sheetData>\
        <hyperlinks>\
        <hyperlink ref=\"B2\" r:id=\"rId1\" display=\"Report\"/>\
        <hyperlink ref=\"C3\" location=\"S!A1\" display=\"Top\"/>\
        <hyperlink ref=\"D4:E5\" r:id=\"rId2\"/>\
        <hyperlink ref=\"B2\" r:id=\"rId2\"/>\
        <hyperlink ref=\"F6\" r:id=\"rId9\"/>\
        <hyperlink ref=\"nowhere\" r:id=\"rId1\"/>\
        </hyperlinks></worksheet>";
    let file = package_with_links(sheet, &["https://ambre.dev/report", " mailto:a@b.c "]);
    let read = crate::read(&file).expect("the workbook reads");
    let sheet = &read.workbook.sheets[0];
    let link = |at: &str, address: &str| crate::model::Link {
        at: crate::cellref::CellRef::parse(at).expect("a cell"),
        address: address.to_owned(),
    };
    assert_eq!(
        sheet.links,
        vec![
            link("B2", "https://ambre.dev/report"),
            link("D4", "mailto:a@b.c"),
        ]
    );
    let count = |outcome| read.report.count(XlsxConstruct::Hyperlink, outcome).get();
    assert_eq!(count(Outcome::Carried), 1);
    assert_eq!(count(Outcome::Approximated), 1);
    assert_eq!(count(Outcome::Dropped), 4);
    assert!(
        matches!(&sheet.cells[0].content, Content::Value(crate::model::Value::Text(t)) if t == "Report"),
        "the text stays the cell's value"
    );
}

/// Each link of a workbook leaves as a hyperlink whose relationship is an
/// external target, and reads back as it was. A sheet
/// with no link writes no `hyperlinks` element.
#[test]
fn links_round_trip_through_the_package() {
    let mut first = empty_sheet();
    first.links = vec![
        crate::model::Link {
            at: crate::cellref::CellRef::parse("A1").expect("a cell"),
            address: "https://ambre.dev/?a=1&b=2".to_owned(),
        },
        crate::model::Link {
            at: crate::cellref::CellRef::parse("C5").expect("a cell"),
            address: "mailto:a@b.c".to_owned(),
        },
    ];
    let second = Sheet::named(Validated::parse("T".to_owned()).expect("a name"));
    let workbook = crate::model::Workbook {
        sheets: vec![first.clone(), second],
        styles: vec![CellStyle::default()],
        media: ambre_core::index::IdxVec::new(),
    };
    let written = crate::write(&workbook).expect("the workbook writes");
    assert_eq!(
        written
            .report
            .count(XlsxConstruct::Hyperlink, Outcome::Carried)
            .get(),
        2
    );
    let read = crate::read(&written.bytes).expect("the workbook reads");
    assert_eq!(read.workbook.sheets[0].links, first.links);
    assert!(read.workbook.sheets[1].links.is_empty());
    let mut package = crate::opc::Package::open(written.bytes.as_bytes()).expect("a package");
    let sheet =
        |n: usize| PartName::new(&format!("/xl/worksheets/sheet{n}.xml")).expect("a part name");
    let rels = package.relationships(&sheet(1)).expect("the relationships");
    assert!(rels.iter().all(
        |rel| matches!(rel.target, crate::opc::RelTarget::External(_))
            && rel.kind.as_str().ends_with("/hyperlink")
    ));
    let xml = |package: &mut crate::opc::Package<'_>, n| {
        let data = package.part(&sheet(n)).expect("the part").expect("a part");
        String::from_utf8_lossy(data.as_bytes()).into_owned()
    };
    // The schema orders the links after the merges and before the margins.
    assert!(xml(&mut package, 1).contains(
        "<hyperlinks><hyperlink ref=\"A1\" r:id=\"rId1\"/><hyperlink ref=\"C5\" r:id=\"rId2\"/></hyperlinks><pageMargins"
    ));
    assert!(!xml(&mut package, 2).contains("hyperlink"));
}

/// A sheet's conditional formats read with the style each
/// `dxfId` names. An icon set and a scale without its colours are dropped and
/// counted. So is a rule of an extension alone, which states its ranges in a
/// child. A style that loses its italic is counted approximated.
#[test]
fn a_conditional_format_reads_or_is_counted_dropped() {
    use crate::conditional::{CellIs, Condition, Highlight};
    let xml = b"<worksheet><sheetData/>\
        <conditionalFormatting sqref=\"A1:A9 C1\"><cfRule type=\"cellIs\" dxfId=\"0\" \
        priority=\"2\" operator=\"between\"><formula>1</formula><formula>$B$1</formula>\
        </cfRule><cfRule type=\"iconSet\" priority=\"3\"/>\
        </conditionalFormatting><conditionalFormatting sqref=\"B1\"><cfRule \
        type=\"containsText\" dxfId=\"1\" priority=\"1\" operator=\"containsText\" \
        text=\"a&amp;b\"><formula>NOT(ISERROR(SEARCH(\"a&amp;b\",B1)))</formula></cfRule>\
        <cfRule type=\"colorScale\" priority=\"4\"><colorScale/></cfRule>\
        </conditionalFormatting><extLst><ext><x14:conditionalFormattings>\
        <x14:conditionalFormatting><x14:cfRule type=\"dataBar\" id=\"x\"/>\
        <xm:sqref>D1</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings>\
        </ext></extLst></worksheet>";
    let red = Highlight {
        fg: None,
        bg: Some(ambre_core::Rgb::from_bits(0xff_00_00)),
        weight: ambre_core::Weight::Bold,
    };
    let dxfs = [
        (red, crate::report::Outcome::Carried),
        (red, crate::report::Outcome::Approximated),
    ];
    let context = SheetContext {
        dxfs: &dxfs,
        ..sheet_context()
    };
    let mut sheet = empty_sheet();
    let mut report = Report::default();
    let read = read_sheet(xml, &context, WHOLE, &mut sheet, &mut report);
    assert!(read.is_ok());
    let tests: Vec<&Condition> = sheet.conditional_formats.iter().map(|c| &c.test).collect();
    assert_eq!(
        tests,
        [
            &Condition::Compare {
                op: CellIs::Between,
                first: "1".into(),
                second: "$B$1".into(),
            },
            &Condition::Contains("a&b".into()),
        ]
    );
    assert_eq!(sheet.conditional_formats[0].ranges.len(), 2);
    assert_eq!(sheet.conditional_formats[0].priority, 2);
    assert_eq!(sheet.conditional_formats[1].highlight, red);
    let count = |outcome| {
        report
            .count(crate::report::XlsxConstruct::ConditionalFormat, outcome)
            .get()
    };
    assert_eq!(count(crate::report::Outcome::Carried), 1);
    assert_eq!(count(crate::report::Outcome::Approximated), 1);
    assert_eq!(count(crate::report::Outcome::Dropped), 3);
}

/// A scale, a bar and a ranking read from Excel's own words. An
/// end Trame does not keep, a gradient and a rule over two ranges are counted
/// approximated. The two halves of a bar count once.
#[test]
fn a_rule_over_a_range_says_what_it_lost() {
    use crate::conditional::{Condition, RankEnd, RankUnit};
    use crate::report::Outcome;
    let read = |rules: &str, extension: &str| {
        let xml = format!("<worksheet><sheetData/>{rules}<extLst>{extension}</extLst></worksheet>");
        let (mut sheet, mut report) = (empty_sheet(), Report::default());
        let context = sheet_context();
        let read = read_sheet(xml.as_bytes(), &context, WHOLE, &mut sheet, &mut report);
        assert!(read.is_ok());
        let count = |outcome| {
            report
                .count(crate::report::XlsxConstruct::ConditionalFormat, outcome)
                .get()
        };
        let counts = [
            count(Outcome::Carried),
            count(Outcome::Approximated),
            count(Outcome::Dropped),
        ];
        let tests: Vec<Condition> = sheet
            .conditional_formats
            .into_iter()
            .map(|c| c.test)
            .collect();
        (tests, counts)
    };
    let over = |sqref: &str, rule: &str| {
        format!("<conditionalFormatting sqref=\"{sqref}\">{rule}</conditionalFormatting>")
    };
    let (red, green) = (
        ambre_core::Rgb::from_bits(0xF8_69_6B),
        ambre_core::Rgb::from_bits(0x63_BE_7B),
    );
    let scale = |middle: &str| {
        format!(
            "<cfRule type=\"colorScale\" priority=\"1\"><colorScale><cfvo type=\"min\"/>{middle}\
             <cfvo type=\"max\"/><color rgb=\"FFF8696B\"/><color rgb=\"FF63BE7B\"/>\
             <color rgb=\"FFF8696B\"/></colorScale></cfRule>"
        )
    };
    let three = Condition::Scale {
        low: red,
        middle: Some(green),
        high: red,
    };
    let median = scale("<cfvo type=\"percentile\" val=\"50\"/>");
    assert_eq!(
        read(&over("A1:A9", &median), ""),
        (vec![three.clone()], [1, 0, 0])
    );
    assert_eq!(
        read(&over("A1:A9 C1:C9", &median), ""),
        (vec![three.clone()], [0, 1, 0])
    );
    let number = scale("<cfvo type=\"num\" val=\"3\"/>");
    assert_eq!(read(&over("A1:A9", &number), ""), (vec![three], [0, 1, 0]));

    let bar = over(
        "B1:B9",
        "<cfRule type=\"dataBar\" priority=\"2\"><dataBar><cfvo type=\"min\"/>\
         <cfvo type=\"max\"/><color rgb=\"FF63BE7B\"/></dataBar><extLst><ext>\
         <x14:id>{A}</x14:id></ext></extLst></cfRule>",
    );
    let half = |id: &str, look: &str| {
        format!(
            "<x14:conditionalFormatting><x14:cfRule type=\"dataBar\" id=\"{id}\"><x14:dataBar \
             {look}><x14:cfvo type=\"autoMin\"/><x14:cfvo type=\"autoMax\"/></x14:dataBar>\
             </x14:cfRule><xm:sqref>B1:B9</xm:sqref></x14:conditionalFormatting>"
        )
    };
    let solid = "gradient=\"0\" negativeBarColorSameAsPositive=\"1\"";
    let kept = vec![Condition::Bar(green)];
    assert_eq!(read(&bar, &half("{A}", solid)), (kept.clone(), [1, 0, 0]));
    let below = |rgb: &str| {
        let plain = half("{A}", "gradient=\"0\"");
        let colour = format!("<x14:negativeFillColor rgb=\"{rgb}\"/></x14:dataBar>");
        plain.replace("</x14:dataBar>", &colour)
    };
    assert_eq!(read(&bar, &below("FF63BE7B")), (kept.clone(), [1, 0, 0]));
    assert_eq!(read(&bar, &below("FFFF0000")), (kept.clone(), [0, 1, 0]));
    assert_eq!(read(&bar, &half("{A}", "")), (kept.clone(), [0, 1, 0]));
    assert_eq!(read(&bar, ""), (kept.clone(), [0, 1, 0]), "no other half");
    assert_eq!(read(&bar, &half("{B}", solid)), (kept, [0, 1, 1]));

    let top = over(
        "C1:C9",
        "<cfRule type=\"top10\" priority=\"3\" percent=\"1\" bottom=\"1\" rank=\"20\"/>",
    );
    let lowest = Condition::Ranking {
        end: RankEnd::Lowest,
        unit: RankUnit::Percent,
        rank: ambre_core::Count::new(20),
    };
    assert_eq!(read(&top, ""), (vec![lowest], [1, 0, 0]));
}
