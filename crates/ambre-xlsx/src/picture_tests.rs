//! The pictures of a sheet, out to a file and back.

use ambre_core::index::Pos;
use ambre_core::{Count, Orientation, Point, Px, Size, Validated};

use ambre_core::Payload;
use ambre_core::index::IdxVec;

use super::*;
use crate::cellref::CellRef;
use crate::floating::{Anchor, Corner, Floating, FloatingKind, Tie};
use crate::model::{CellStyle, Sheet, Workbook};
use crate::opc::{self, Package, PackageWriter, PartName, RelKind, RelTarget};
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::{Exported, Imported, read, read_ods, write, write_ods};

fn upright(bytes: Vec<u8>) -> PictureFile {
    PictureFile {
        bytes: Payload::new(bytes),
        turn: Orientation::Upright,
    }
}

fn png(tail: &[u8]) -> PictureFile {
    upright([b"\x89PNG\r\n\x1a\n", tail].concat())
}

fn jpeg() -> PictureFile {
    upright(b"\xff\xd8\xff\xe0 a photograph".to_vec())
}

fn corner(row: u32, col: u32) -> Corner {
    Corner {
        cell: CellRef::new(Pos::new(row), Pos::new(col)).expect("a cell of the sheet"),
        inset: Point::new(Px::new(4.0), Px::new(7.0)),
    }
}

fn picture(anchor: Anchor, slot: u32) -> Floating {
    Floating {
        anchor,
        description: "A <red> square & more".to_owned(),
        kind: FloatingKind::Picture(Pos::new(slot)),
    }
}

fn on_corner(row: u32) -> Anchor {
    Anchor::Corner {
        from: corner(row, 1),
        size: Size::new(Px::new(480.0), Px::new(288.0)),
    }
}

fn workbook(sheets: Vec<Vec<Floating>>, media: IdxVec<MediaSlot, Option<PictureFile>>) -> Workbook {
    let sheets = sheets.into_iter().zip(1..).map(|(floating, nth)| {
        let mut sheet = Sheet::named(Validated::parse(format!("S{nth}")).expect("a name"));
        sheet.floating = floating;
        sheet
    });
    Workbook {
        sheets: sheets.collect(),
        styles: vec![CellStyle::default()],
        media,
    }
}

fn media(files: impl IntoIterator<Item = PictureFile>) -> IdxVec<MediaSlot, Option<PictureFile>> {
    files.into_iter().map(Some).collect()
}

/// Each picture comes back on its cells, with its words, its place in the
/// stack and the bytes of its file. Two pictures of one file share a part.
#[test]
fn a_picture_comes_back_from_both_files() {
    let between = |tie| Anchor::Between {
        from: corner(1, 2),
        to: corner(9, 7),
        tie,
    };
    let first = vec![
        picture(on_corner(3), 0),
        picture(between(Tie::MovesAndSizes), 1),
        picture(on_corner(5), 0),
    ];
    let book = workbook(
        vec![first, vec![picture(on_corner(1), 1)]],
        media([png(b"one"), jpeg()]),
    );
    let xlsx = write(&book).expect("a workbook that writes");
    let ods = write_ods(&book).expect("a spreadsheet that writes");
    let from_xlsx = read(&xlsx.bytes).expect("a workbook that reads");
    let from_ods = read_ods(&ods.bytes).expect("a spreadsheet that reads");
    for (written, back) in [(xlsx.report, from_xlsx), (ods.report, from_ods)] {
        assert_eq!(back.workbook.media, book.media);
        for (was, is) in book.sheets.iter().zip(&back.workbook.sheets) {
            assert_eq!(was.floating, is.floating);
        }
        for report in [&written, &back.report] {
            let carried = report.count(XlsxConstruct::Picture, Outcome::Carried);
            assert_eq!(carried, Count::new(4));
            assert!(report.is_lossless());
        }
    }
}

/// A picture whose file is not here, or is of a format no reader of the file
/// takes from Ambre, is left out and named. The rest leaves.
#[test]
fn a_picture_without_its_file_is_named() {
    let slots = (0..3).map(|slot| picture(on_corner(slot), slot)).collect();
    let files = [Some(jpeg()), None, Some(upright(b"GIF89a".to_vec()))];
    let book = workbook(vec![slots], files.into_iter().collect());
    let of = |written: Result<Exported, _>, read: fn(&_) -> Result<Imported, _>| {
        let written = written.expect("a workbook that writes");
        let dropped = written
            .report
            .count(XlsxConstruct::Picture, Outcome::Dropped);
        assert_eq!(dropped, Count::new(2));
        let back = read(&written.bytes)
            .expect("a workbook that reads")
            .workbook;
        let floating = back.sheets.into_iter().map(|sheet| sheet.floating.len());
        assert_eq!(floating.collect::<Vec<_>>(), [1]);
    };
    of(write(&book), read);
    of(write_ods(&book), read_ods);
}

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const IMAGE: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/image");
const SHEET: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet");
const DRAWING: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing");

/// The import of a sheet that shows `file` in a picture of the fill `fill` and
/// the shape `shape`. No file is a link outside of the workbook.
fn import(fill: &str, shape: &str, file: Option<&[u8]>) -> Imported {
    let name = |text: &str| PartName::new(text).expect("a part name");
    let bytes = |text: String| Payload::new(text.into_bytes());
    let mut package = PackageWriter::new();
    let (book, sheet) = (name("xl/workbook.xml"), name("xl/worksheets/sheet1.xml"));
    let (drawing, image) = (name("xl/drawings/drawing1.xml"), name("xl/media/a.png"));
    let root = opc::root();
    package.relate(
        &root,
        RelKind::OFFICE_DOCUMENT,
        RelTarget::Part(book.clone()),
    );
    let first = package.relate(&book, SHEET, RelTarget::Part(sheet.clone()));
    package.relate(&sheet, DRAWING, RelTarget::Part(drawing.clone()));
    let target = match file {
        Some(_) => RelTarget::Part(image.clone()),
        None => RelTarget::External("https://example.com/a.png".to_owned()),
    };
    let id = package.relate(&drawing, IMAGE, target);
    let corner = "<xdr:col>0</xdr:col><xdr:row>0</xdr:row>";
    package.part(
        book,
        None,
        bytes(format!(
            "<workbook xmlns:r=\"x\"><sheets><sheet name=\"A\" r:id=\"{}\"/></sheets></workbook>",
            first.as_str()
        )),
    );
    package.part(sheet, None, bytes("<worksheet/>".to_owned()));
    package.part(
        drawing,
        None,
        bytes(format!(
            "<xdr:wsDr \
             xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\" \
             xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
             xmlns:r=\"{REL}\"><xdr:twoCellAnchor><xdr:from>{corner}</xdr:from>\
             <xdr:to>{corner}</xdr:to><xdr:pic><xdr:blipFill><a:blip r:embed=\"{}\"/>{fill}\
             </xdr:blipFill><xdr:spPr>{shape}</xdr:spPr></xdr:pic></xdr:twoCellAnchor></xdr:wsDr>",
            id.as_str()
        )),
    );
    if let Some(file) = file {
        package.part(image, None, Payload::new(file.to_vec()));
    }
    let bytes = package.finish().expect("a package");
    read(&bytes.into_role()).expect("a workbook that reads")
}

/// A picture the file crops, or turns otherwise than by quarters, shows whole and upright, and the report
/// says so.
#[test]
fn a_cropped_picture_shows_whole_and_is_named() {
    let file = png(b"");
    for (fill, shape, outcome) in [
        ("", "<a:xfrm/>", Outcome::Carried),
        ("<a:srcRect/>", "<a:xfrm rot=\"0\"/>", Outcome::Carried),
        ("<a:srcRect l=\"10000\"/>", "", Outcome::Approximated),
        ("", "<a:xfrm rot=\"2700000\"/>", Outcome::Approximated),
    ] {
        let read = import(fill, shape, Some(file.bytes.as_bytes()));
        let named = read.report.count(XlsxConstruct::Picture, outcome);
        assert_eq!(named, Count::new(1), "{fill} {shape}");
        assert_eq!(read.workbook.media, media([file.clone()]));
    }
}

/// A picture whose file is outside of the workbook, or is none Ambre stores,
/// costs itself. The book the sheet takes holds none, and the report says so.
#[test]
fn a_picture_that_does_not_come_in_is_named() {
    for file in [None, Some(&b"GIF89a"[..]), Some(b""), Some(b"\x89PN")] {
        let Imported {
            workbook,
            mut report,
        } = import("", "", file);
        let book = crate::book::book_of(&workbook, &mut report);
        let floating = book.sheets.iter().map(|sheet| sheet.floating.len());
        assert_eq!(floating.collect::<Vec<_>>(), [0]);
        let count = |report: &Report, outcome| report.count(XlsxConstruct::Picture, outcome);
        assert_eq!(count(&report, Outcome::Dropped), Count::new(1), "{file:?}");
        assert_eq!(count(&report, Outcome::Carried), Count::ZERO, "{file:?}");
    }
}

/// A workbook with a picture and no chart names no chart part, and its picture
/// states its type.
#[test]
fn a_picture_part_states_its_type() {
    let book = workbook(vec![vec![picture(on_corner(0), 0)]], media([jpeg()]));
    let written = write(&book).expect("a workbook that writes");
    let mut package = Package::open(written.bytes.as_bytes()).expect("a package");
    let part = |name: &str| PartName::new(name).expect("a part name");
    assert!(matches!(
        package.part(&part("xl/theme/theme1.xml")),
        Ok(None)
    ));
    let types = package.part(&part("[Content_Types].xml"));
    let types = types.expect("it reads").expect("it stands");
    let types = String::from_utf8_lossy(types.as_bytes());
    let named = "<Override PartName=\"/xl/media/image1.jpeg\" ContentType=\"image/jpeg\"/>";
    assert!(types.contains(named), "{types}");
}

/// A picture keeps its turn and the box it shows in, on a cell, between two and
/// on the sheet itself. OpenDocument writes no mirror, nor the end of a turned
/// picture, and its report says so.
#[test]
fn a_turned_picture_comes_back_from_both_files() {
    let size = Size::new(Px::new(200.0), Px::new(320.0));
    let at = Point::new(Px::new(40.0), Px::new(60.0));
    let anchors = [
        Anchor::Corner {
            from: corner(3, 1),
            size,
        },
        Anchor::Between {
            from: corner(1, 2),
            to: corner(9, 7),
            tie: Tie::MovesAndSizes,
        },
        Anchor::Page { at, size },
    ];
    for turn in (1..=8).map(Orientation::of_exif) {
        let file = PictureFile { turn, ..jpeg() };
        let objects = anchors.map(|anchor| picture(anchor, 0)).to_vec();
        let book = workbook(vec![objects], media([file]));
        let xlsx = write(&book).expect("a workbook that writes");
        assert!(xlsx.report.is_lossless());
        let back = read(&xlsx.bytes).expect("a workbook that reads");
        assert_eq!(back.workbook.media, book.media, "{turn:?}");
        assert_eq!(
            back.workbook.sheets[0].floating, book.sheets[0].floating,
            "{turn:?}"
        );

        let ods = write_ods(&book).expect("a spreadsheet that writes");
        let mirrored = matches!(
            turn,
            Orientation::FlipHorizontal
                | Orientation::FlipVertical
                | Orientation::Transpose
                | Orientation::Transverse
        );
        let loses = match turn {
            Orientation::Upright => 0,
            _ if mirrored => 3,
            _ => 1,
        };
        let lost = ods
            .report
            .count(XlsxConstruct::Picture, Outcome::Approximated);
        assert_eq!(lost, Count::new(loses), "{turn:?}");
        let back = read_ods(&ods.bytes).expect("a spreadsheet that reads");
        if !mirrored {
            assert_eq!(back.workbook.media, book.media, "{turn:?}");
        }
        assert_eq!(boxes(&back.workbook), boxes(&book), "{turn:?}");
    }
}

/// Where each object of the first sheet stands and its size, in hundredths of a
/// pixel.
fn boxes(book: &Workbook) -> Vec<[i32; 4]> {
    let sheet = &book.sheets[0];
    let of = |object: &Floating| {
        let at = match object.anchor {
            Anchor::Corner { from, .. } | Anchor::Between { from, .. } => sheet.place_of(from),
            Anchor::Page { at, .. } => at,
        };
        let size = sheet.size_of(&object.anchor);
        [at.x, at.y, size.width, size.height].map(|side| (side.get() * 100.0).round() as i32)
    };
    sheet.floating.iter().map(of).collect()
}

/// One part shown at two turns is two files, and a turn of no quarter is none.
#[test]
fn a_part_shown_at_two_turns_is_two_files() {
    let file = jpeg();
    let read = |shape| {
        import("", shape, Some(file.bytes.as_bytes()))
            .workbook
            .media
    };
    let turned = PictureFile {
        turn: Orientation::Rotate90,
        ..file.clone()
    };
    assert_eq!(read("<a:xfrm rot=\"-16200000\"/>"), media([turned.clone()]));
    assert_eq!(read("<a:xfrm rot=\"2700000\"/>"), media([file.clone()]));
    let part = PartName::new("xl/media/image1.jpeg").expect("a part name");
    let mut cited = CitedMedia::default();
    let first = cited.slot(part.clone(), Orientation::Upright);
    let second = cited.slot(part.clone(), Orientation::Rotate90);
    assert_ne!(first, second);
    assert_eq!(cited.slot(part, Orientation::Upright), first);
}
