use ambre_core::FileRefusal;
use ambre_draw::Payload;
use ambre_prose_form::{FormReport, IrBlock, IrRun, OwnStyle, ProseIr};

use super::*;
use crate::{Conversion, ConvertError, Converted, decode_answer, encode_request};

fn round_trip(conversion: &Conversion) -> Result<Converted, ConvertError> {
    decode_answer(&run(&encode_request(conversion)?))
}

/// The form crosses into the module and back as bytes. It is written as
/// a Word package, then read back through the same module as the form it
/// was, with no loss reported.
#[test]
fn a_form_written_by_the_module_reads_back_through_it() {
    let ir = ProseIr {
        blocks: vec![IrBlock::Paragraph {
            style: None,
            tabs: Vec::new(),
            styled: OwnStyle::Plain,
            runs: vec![IrRun::plain("hello")],
            format: Default::default(),
            drop_cap: None,
        }],
        ..ProseIr::default()
    };
    let form = ambre_prose_form::encode(&ir).expect("the form encodes");
    let Ok(Converted::Written { file, report }) = round_trip(&Conversion::WriteDocx {
        form,
        zone: ambre_prose_form::TimeZone::UTC,
    }) else {
        panic!("a write answers a file");
    };
    let report: FormReport = ambre_prose_form::decode(&report).expect("the report decodes");
    assert!(report.entries().is_empty());
    let Ok(Converted::Form(bytes)) = round_trip(&Conversion::ReadDocx {
        data: file,
        zone: ambre_prose_form::TimeZone::UTC,
    }) else {
        panic!("a read answers a form");
    };
    let (back, _): (ProseIr, FormReport) =
        ambre_prose_form::decode(&bytes).expect("the form decodes");
    assert_eq!(back, ir);
}

/// The form crosses into the module as an OpenDocument text too, and
/// reads back through the same module as the form it was.
#[test]
fn a_form_written_as_an_odt_by_the_module_reads_back_through_it() {
    let ir = ProseIr {
        blocks: vec![IrBlock::Paragraph {
            style: None,
            tabs: Vec::new(),
            styled: OwnStyle::Plain,
            runs: vec![IrRun::plain("hello")],
            format: Default::default(),
            drop_cap: None,
        }],
        ..ProseIr::default()
    };
    let form = ambre_prose_form::encode(&ir).expect("the form encodes");
    let Ok(Converted::Written { file, report }) = round_trip(&Conversion::WriteOdt {
        form,
        zone: ambre_prose_form::TimeZone::UTC,
    }) else {
        panic!("a write answers a file");
    };
    let report: FormReport = ambre_prose_form::decode(&report).expect("the report decodes");
    assert!(report.entries().is_empty());
    let Ok(Converted::Form(bytes)) = round_trip(&Conversion::ReadOdt {
        data: file,
        zone: ambre_prose_form::TimeZone::UTC,
    }) else {
        panic!("a read answers a form");
    };
    let (back, _): (ProseIr, FormReport) =
        ambre_prose_form::decode(&bytes).expect("the form decodes");
    assert_eq!(back, ir);
}

/// The lines of a code block come back as one block from each
/// of the four text formats. Its empty lines and its leading spaces are kept.
#[test]
fn the_lines_of_a_code_block_survive_every_text_format() {
    use ambre_prose_form::TimeZone;
    // The second one ends on an empty line.
    for text in ["fn main() {\n    let a = 1 < 2 && b;\n\n\tend();\n}", "a\n"] {
        let code = IrBlock::CodeBlock {
            lang: None,
            text: text.to_owned(),
        };
        let ir = ProseIr {
            blocks: vec![code.clone()],
            ..ProseIr::default()
        };
        let form = || ambre_prose_form::encode(&ir).expect("the form encodes");
        let writes = [
            Conversion::WriteDocx {
                form: form(),
                zone: TimeZone::UTC,
            },
            Conversion::WriteOdt {
                form: form(),
                zone: TimeZone::UTC,
            },
            Conversion::WriteMarkdown { form: form() },
            Conversion::WriteHtml { form: form() },
        ];
        for write in writes {
            let Ok(Converted::Written { file, .. }) = round_trip(&write) else {
                panic!("a write answers a file");
            };
            let source = || String::from_utf8(file.as_bytes().to_vec()).expect("a text");
            let read = match &write {
                Conversion::WriteDocx { .. } => Conversion::ReadDocx {
                    data: file.clone(),
                    zone: TimeZone::UTC,
                },
                Conversion::WriteOdt { .. } => Conversion::ReadOdt {
                    data: file.clone(),
                    zone: TimeZone::UTC,
                },
                Conversion::WriteMarkdown { .. } => Conversion::ReadMarkdown { text: source() },
                _ => Conversion::ReadHtmlDocument { html: source() },
            };
            let Ok(Converted::Form(bytes)) = round_trip(&read) else {
                panic!("a read answers a form");
            };
            let (back, _): (ProseIr, FormReport) =
                ambre_prose_form::decode(&bytes).expect("the form decodes");
            assert_eq!(
                back.blocks,
                std::slice::from_ref(&code),
                "{:?}",
                write.family()
            );
        }
    }
}

/// A file that is no package answers the reader's refusal as its kind.
#[test]
fn noise_is_refused_as_no_package() {
    assert_eq!(
        round_trip(&Conversion::ReadDocx {
            data: Payload::new(b"not a package".to_vec()),
            zone: ambre_prose_form::TimeZone::UTC,
        }),
        Err(ConvertError::Refused(FileRefusal::NotAPackage))
    );
}

/// Trame's form of a workbook crosses into the module as bytes and
/// leaves as an xlsx file. It reads back through the same module as the
/// form it was. A Trame formula takes its Excel text on the way.
#[test]
fn a_book_written_by_the_module_reads_back_through_it() {
    use ambre_xlsx::book::{Book, BookCell, BookContent, BookSheet};
    use ambre_xlsx::model::{Value, Visibility};
    let at = |t: &str| ambre_xlsx::cellref::CellRef::parse(t).unwrap();
    let shown = BookSheet {
        name: "Shown".to_owned(),
        visibility: Visibility::Visible,
        cells: Vec::new(),
        merges: Vec::new(),
        column_widths: Vec::new(),
        row_heights: Vec::new(),
        frozen: ambre_xlsx::model::FrozenPane::NONE,
        notes: Vec::new(),
        links: Vec::new(),
        validations: Vec::new(),
        conditional_formats: Vec::new(),
        floating: Vec::new(),
        pivots: Vec::new(),
    };
    let book = Book {
        sheets: vec![
            shown,
            BookSheet {
                name: "Data: 2026".to_owned(),
                visibility: Visibility::Hidden,
                cells: vec![
                    BookCell {
                        at: at("A1"),
                        content: BookContent::Literal("2.5".to_owned()),
                        style: ambre_xlsx::model::StyleId::DEFAULT,
                    },
                    BookCell {
                        at: at("A2"),
                        content: BookContent::Formula {
                            trame: ambre_core::Validated::parse("=IFS(A1>1,A1)".to_owned()).ok(),
                            excel: None,
                            cached: Value::Number(2.5),
                        },
                        style: ambre_xlsx::model::StyleId::DEFAULT,
                    },
                ],
                merges: Vec::new(),
                column_widths: Vec::new(),
                row_heights: Vec::new(),
                frozen: ambre_xlsx::model::FrozenPane::NONE,
                notes: Vec::new(),
                links: Vec::new(),
                validations: Vec::new(),
                conditional_formats: Vec::new(),
                floating: Vec::new(),
                pivots: Vec::new(),
            },
        ],
        styles: vec![Payload::new(Vec::new())],
        media: ambre_xlsx::picture::Media::new(),
    };
    let Ok(Converted::WrittenWorkbook { file, report }) = round_trip(&Conversion::WriteXlsx {
        workbook: crate::encode_workbook(&book).unwrap(),
    }) else {
        panic!("a write answers a file");
    };
    // The same book leaves as an OpenDocument spreadsheet, and reads back
    // as the same form the xlsx file reads back as.
    let Ok(Converted::WrittenWorkbook { file: ods, .. }) = round_trip(&Conversion::WriteOds {
        workbook: crate::encode_workbook(&book).unwrap(),
    }) else {
        panic!("a write answers a file");
    };
    let Ok(Converted::Workbook(from_ods)) = round_trip(&Conversion::ReadOds { data: ods }) else {
        panic!("a read answers a workbook");
    };
    let Ok(Converted::Workbook(from_xlsx)) =
        round_trip(&Conversion::ReadXlsx { data: file.clone() })
    else {
        panic!("a read answers a workbook");
    };
    let from_ods: (Book, ambre_xlsx::Report) = crate::decode_workbook(&from_ods).unwrap();
    let from_xlsx: (Book, ambre_xlsx::Report) = crate::decode_workbook(&from_xlsx).unwrap();
    assert_eq!(from_ods.0, from_xlsx.0);
    let report: ambre_xlsx::Report = crate::decode_workbook(&report).unwrap();
    assert_eq!(
        report.count(
            ambre_xlsx::report::XlsxConstruct::Sheet,
            ambre_xlsx::report::Outcome::Approximated
        ),
        ambre_core::Count::new(1),
        "the name Excel refuses is reported"
    );
    let Ok(Converted::Workbook(bytes)) = round_trip(&Conversion::ReadXlsx { data: file }) else {
        panic!("a read answers a workbook");
    };
    let (back, _): (Book, ambre_xlsx::Report) = crate::decode_workbook(&bytes).unwrap();
    let sheet = &back.sheets[1];
    assert_eq!(sheet.name, "Data_ 2026");
    assert_eq!(sheet.visibility, Visibility::Hidden);
    assert_eq!(
        sheet.cells[0].content,
        BookContent::Literal("2.5".to_owned())
    );
    assert_eq!(
        sheet.cells[1].content,
        BookContent::Formula {
            trame: ambre_core::Validated::parse("=IFS(A1>1,A1)".to_owned()).ok(),
            excel: ambre_core::Validated::parse("_xlfn.IFS(A1>1,A1)".to_owned()).ok(),
            cached: Value::Number(2.5),
        }
    );
}

/// An OpenDocument presentation crosses into the module. It comes back
/// as the deck the PowerPoint reader answers: one slide per page, with
/// its notes.
#[test]
fn an_odp_reads_through_the_module_as_a_deck() {
    use ambre_pptx::opc::PartName;
    use ambre_pptx::opc::odf::{OdfType, OdfWriter};
    let content = concat!(
        r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" "#,
        r#"xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" "#,
        r#"xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" "#,
        r#"xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" "#,
        r#"xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0">"#,
        r#"<office:body><office:presentation><draw:page draw:name="Intro">"#,
        r#"<draw:frame svg:x="1cm" svg:y="1cm" svg:width="5cm" svg:height="2cm"><draw:text-box><text:p>Hello</text:p></draw:text-box></draw:frame>"#,
        r#"<presentation:notes><draw:frame presentation:class="notes"><draw:text-box><text:p>Say hi.</text:p></draw:text-box></draw:frame></presentation:notes>"#,
        r#"</draw:page></office:presentation></office:body></office:document-content>"#,
    );
    let mut w = OdfWriter::new(OdfType::PRESENTATION);
    w.part(
        PartName::new("content.xml").expect("a part name"),
        OdfType::XML,
        Payload::new(content.as_bytes().to_vec()),
    );
    let file = w.finish().expect("the package writes");
    let Ok(Converted::Deck { deck, thumbs }) = round_trip(&Conversion::ReadOdp {
        data: file.into_role(),
        bound: ambre_core::Size::new(
            ambre_core::Px::<ambre_core::Image>::new(4096),
            ambre_core::Px::<ambre_core::Image>::new(4096),
        ),
    }) else {
        panic!("a read answers a deck");
    };
    let read = crate::decode_imported_deck(&deck).expect("the deck decodes");
    assert_eq!(read.deck.slides.len(), 1);
    assert_eq!(read.deck.slides[0].name, "Intro");
    assert_eq!(read.deck.slides[0].notes, "Say hi.");
    assert_eq!(read.deck.slides[0].items.len(), 1);
    assert!(thumbs.is_empty());
}

/// A deck of one slide that holds the pictures of `files`, in order.
fn deck_of(files: &[Vec<u8>]) -> ambre_pptx::model::ImportedDeck {
    use ambre_pptx::model::{Deck, ImportedDeck, Item, Picture, PictureFormat, Placement, Slide};
    let picture = |file: &Vec<u8>| {
        Item::Picture(Picture {
            name: "Logo".to_owned(),
            at: Placement::default(),
            format: PictureFormat::Png,
            bytes: Payload::new(file.clone()),
        })
    };
    ImportedDeck {
        deck: Deck {
            slides: vec![Slide {
                items: files.iter().map(picture).collect(),
                ..Slide::default()
            }],
            ..Deck::default()
        },
        ..ImportedDeck::default()
    }
}

/// The largest picture a deck may embed.
fn edge_bound() -> ambre_core::Size<ambre_core::Px<ambre_core::Image>> {
    ambre_core::Size::new(ambre_core::Px::new(8_192), ambre_core::Px::new(8_192))
}

/// Each PNG of a deck answers its thumbnail, at the size the
/// board stores. One that does not decode answers none, in its own place.
#[test]
fn each_png_of_a_deck_answers_its_thumbnail() {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(512, 256, image::Rgba([9, 8, 7, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a picture");
    let deck = deck_of(&[png.clone(), b"no picture".to_vec(), png]);
    let Ok(Converted::Deck { thumbs, .. }) = super::dispatch::read_deck(deck, edge_bound()) else {
        panic!("a deck");
    };
    let sizes: Vec<_> = thumbs
        .iter()
        .map(|t| {
            t.as_ref()
                .map(|p| (p.size.width.get(), p.size.height.get()))
        })
        .collect();
    assert_eq!(sizes, [Some((256, 128)), None, Some((256, 128))]);
}

/// A deck whose pictures pass the decode budget is refused
/// whole. A picture every slide repeats is decoded once, so it counts once.
#[test]
fn a_deck_past_the_decode_budget_is_refused() {
    // The header of a PNG at the edge bound, with no pixel behind it.
    let header = |mark: u8| {
        let mut file = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        file.extend([0, 0, 0x20, 0, 0, 0, 0x20, 0, 8, 6, 0, 0, 0, mark]);
        file
    };
    let read = |files: &[Vec<u8>]| super::dispatch::read_deck(deck_of(files), edge_bound());
    let five: Vec<_> = (0..5).map(header).collect();
    assert!(matches!(read(&five), Err(FileRefusal::PastBound)));
    assert!(read(&vec![header(0); 5]).is_ok());
}
