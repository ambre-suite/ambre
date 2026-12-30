//! The notes of a sheet, as Excel writes them and as the writer writes them.

use super::*;
use crate::model::{Sheet, Workbook};
use crate::opc::{Package, PartName};

fn note(at: &str, author: &str, text: &str) -> Note {
    Note {
        at: CellRef::parse(at).expect("a cell reference"),
        author: author.to_owned(),
        text: text.to_owned(),
    }
}

/// A comments part as Excel writes it. The author line is a bold run and the
/// text a second run, beside a phonetic run that is no text, and an entity.
#[test]
fn an_excel_note_reads_without_its_author_line() {
    let part = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<comments xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<authors><author>Ada &amp; co</author><author>Bob</author></authors>
<commentList>
<comment ref="B2" authorId="0"><text><r><rPr><b/></rPr><t>Ada &amp; co:</t></r><r><t xml:space="preserve">
check &lt;this&gt;</t></r><rPh sb="0" eb="1"><t>x</t></rPh></text></comment>
<comment ref="C3" authorId="1"><text><t>plain</t></text></comment>
<comment ref="nowhere" authorId="1"><text><t>lost</t></text></comment>
<comment ref="D4"><text><t>Bob:
no author index</t></text></comment>
</commentList></comments>"#;
    let notes = read_notes(part.as_bytes()).expect("the part reads");
    assert_eq!(
        notes,
        vec![
            note("B2", "Ada & co", "check <this>"),
            note("C3", "Bob", "plain"),
            note("D4", "", "Bob:\nno author index"),
        ]
    );
}

/// A part that declares a document type is refused, as every part is.
#[test]
fn a_comments_part_with_a_document_type_is_refused() {
    let part = r#"<?xml version="1.0"?><!DOCTYPE x [<!ENTITY a "b">]><comments/>"#;
    assert!(read_notes(part.as_bytes()).is_err());
}

/// The notes a workbook carries leave in a comments part and a VML drawing
/// the worksheet names, and read back as they were. A sheet with no note
/// writes neither.
#[test]
fn notes_round_trip_through_the_package() {
    let mut first = Sheet::named(ambre_core::Validated::parse("One".to_owned()).unwrap());
    first.notes = vec![
        note("A1", "Ada", "one\ntwo"),
        note("C5", "Bob", "x < y & z"),
    ];
    let empty = Sheet::named(ambre_core::Validated::parse("Two".to_owned()).unwrap());
    let mut third = Sheet::named(ambre_core::Validated::parse("Three".to_owned()).unwrap());
    third.notes = vec![note("B2", "", "anonymous")];
    let workbook = Workbook {
        sheets: vec![first.clone(), empty, third.clone()],
        styles: vec![crate::model::CellStyle::default()],
        media: ambre_core::index::IdxVec::new(),
    };
    let written = crate::write(&workbook).expect("the workbook writes");
    let read = crate::read(&written.bytes).expect("the workbook reads");
    assert_eq!(read.workbook.sheets[0].notes, first.notes);
    assert!(read.workbook.sheets[1].notes.is_empty());
    assert_eq!(read.workbook.sheets[2].notes, third.notes);

    let mut package = Package::open(written.bytes.as_bytes()).expect("a package");
    let sheet = |n: usize| PartName::new(&format!("/xl/worksheets/sheet{n}.xml")).unwrap();
    let kinds = |package: &mut Package<'_>, n: usize| -> Vec<String> {
        package
            .relationships(&sheet(n))
            .expect("the relationships read")
            .iter()
            .map(|r| {
                r.kind
                    .as_str()
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect()
    };
    assert_eq!(kinds(&mut package, 1), ["comments", "vmlDrawing"]);
    assert!(kinds(&mut package, 2).is_empty());
    let xml = package.part(&sheet(1)).unwrap().expect("the worksheet");
    let xml = std::str::from_utf8(xml.as_bytes()).unwrap();
    assert!(xml.ends_with("<legacyDrawing r:id=\"rId2\"/></worksheet>"));
    let vml = package
        .part(&PartName::new("/xl/drawings/vmlDrawing3.vml").unwrap())
        .unwrap()
        .expect("the drawing of the third sheet");
    let vml = std::str::from_utf8(vml.as_bytes()).unwrap();
    assert!(vml.contains("<o:idmap v:ext=\"edit\" data=\"3\"/>"));
    assert!(vml.contains("<x:Row>1</x:Row><x:Column>1</x:Column>"));
}
