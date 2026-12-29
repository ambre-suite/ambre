//! The pictures of files other writers saved.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_core::{Count, Orientation, Payload};
use ambre_xlsx::Imported;
use ambre_xlsx::floating::{Anchor, FloatingKind, Tie};
use ambre_xlsx::picture::PictureFile;
use ambre_xlsx::report::{Outcome, XlsxConstruct};

fn read(name: &str) -> Imported {
    let path = format!(
        "{}/tests/fixtures/generated/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let bytes = Payload::new(bytes);
    let read = if name.ends_with(".ods") {
        ambre_xlsx::read_ods(&bytes)
    } else {
        ambre_xlsx::read(&bytes)
    };
    read.unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Write the files LibreOffice resaves into `pictures_resaved` and
/// `pictures_turned`, the same pictures on their side, when
/// `AMBRE_PICTURE_SAMPLES` names the folder. A run without it writes nothing.
#[test]
fn the_pictures_write_where_asked() {
    let Ok(folder) = std::env::var("AMBRE_PICTURE_SAMPLES") else {
        return;
    };
    let resaved = read("pictures.xlsx").workbook;
    let mut turned = resaved.clone();
    turned.media = turned.media.into_iter().map(on_its_side).collect();
    for (book, name) in [(resaved, "resaved"), (turned, "turned")] {
        let xlsx = ambre_xlsx::write(&book).unwrap_or_else(|e| panic!("{e}"));
        let ods = ambre_xlsx::write_ods(&book).unwrap_or_else(|e| panic!("{e}"));
        for (file, kind) in [(xlsx, "xlsx"), (ods, "ods")] {
            let path = format!("{folder}/pictures_{name}.{kind}");
            std::fs::write(&path, file.bytes.as_bytes()).unwrap_or_else(|e| panic!("{path}: {e}"));
        }
    }
}

fn on_its_side(file: Option<PictureFile>) -> Option<PictureFile> {
    let turn = Orientation::Rotate90;
    file.map(|file| PictureFile { turn, ..file })
}

/// One object of a file: its cell, its words, whether it takes the size of its
/// cells, and the bytes of its picture. No bytes is the chart.
type Shown = (String, String, bool, Option<Vec<u8>>);

fn objects(book: &Imported) -> Vec<Vec<Shown>> {
    let of = |object: &ambre_xlsx::floating::Floating| {
        let (from, sizes) = match object.anchor {
            Anchor::Corner { from, .. } => (from, false),
            Anchor::Between { from, tie, .. } => (from, tie == Tie::MovesAndSizes),
            Anchor::Page { .. } => panic!("each object holds to a cell"),
        };
        let file = match object.kind {
            FloatingKind::Chart(_) => None,
            FloatingKind::Picture(slot) => {
                let file = book.workbook.media.get(slot).cloned().flatten();
                Some(file.expect("its file is here").bytes.as_bytes().to_vec())
            }
        };
        (
            from.cell.to_string(),
            object.description.clone(),
            sizes,
            file,
        )
    };
    let sheets = book.workbook.sheets.iter();
    sheets
        .map(|sheet| sheet.floating.iter().map(of).collect())
        .collect()
}

/// Four files hold the same pictures: those of two other writers, and what
/// LibreOffice read in the two files the codec wrote. Each keeps its cell, its
/// words, its place in the stack and its file, which two pictures share.
#[test]
fn the_pictures_of_four_files_read_alike() {
    let first = read("pictures.xlsx");
    let shown = objects(&first);
    let named = |sheet: usize| -> Vec<(&str, &str, bool)> {
        shown[sheet]
            .iter()
            .map(|(cell, words, sizes, _)| (cell.as_str(), words.as_str(), *sizes))
            .collect()
    };
    assert_eq!(
        named(0),
        [
            ("D2", "A red box", true),
            ("B8", "A blue box & more", false),
            ("F2", "", false)
        ]
    );
    assert_eq!(named(1), [("C3", "Red again", false)]);
    assert_eq!(shown[0][0].3, shown[1][0].3);
    for name in [
        "pictures.ods",
        "pictures_resaved.xlsx",
        "pictures_resaved.ods",
    ] {
        let book = read(name);
        assert_eq!(objects(&book), shown, "{name}");
        let carried = book.report.count(XlsxConstruct::Picture, Outcome::Carried);
        assert_eq!(carried, Count::new(3), "{name}");
    }
    assert_eq!(first.workbook.media.len().get(), 2);
}

/// LibreOffice shows each picture on its side in the box the codec wrote, and
/// saves it so. It names the cell of the corner it turned, and the box comes
/// back on the cell it starts in, at its own size.
#[test]
fn the_pictures_on_their_side_keep_their_box() {
    let places = |book: &Imported| -> Vec<(String, [i32; 2])> {
        let sheets = book.workbook.sheets.iter();
        let place = |sheet: &ambre_xlsx::model::Sheet, object: &ambre_xlsx::floating::Floating| {
            let (Anchor::Corner { from, .. } | Anchor::Between { from, .. }) = object.anchor else {
                panic!("each object holds to a cell")
            };
            let size = sheet.size_of(&object.anchor);
            let sides = [size.width, size.height].map(|side| side.get().round() as i32);
            (from.cell.to_string(), sides)
        };
        sheets
            .flat_map(|sheet| {
                let objects = sheet.floating.iter();
                let pictures =
                    objects.filter(|object| matches!(object.kind, FloatingKind::Picture(_)));
                pictures.map(move |object| place(sheet, object))
            })
            .collect()
    };
    let drawn = places(&read("pictures.xlsx"));
    for name in ["pictures_turned.xlsx", "pictures_turned.ods"] {
        let book = read(name);
        assert_eq!(places(&book), drawn, "{name}");
        let mut files = book.workbook.media.iter().flatten();
        assert!(files.all(|file| file.turn == Orientation::Rotate90));
    }
}
