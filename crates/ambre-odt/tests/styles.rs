//! The named styles of a text: what the reader lists, what the writer
//! writes, and what a round trip keeps.

use ambre_core::{Bounded, PrintLength, Pt, Redacted};
use ambre_docx::model::{
    Alignment, Block, Inline, Note, NoteKind, Paragraph, ParagraphFormat, ParagraphRole, Run,
    RunFormat, WordDocument, WordId, WordStyle, WordStyleKind,
};

/// A paragraph that names `style`, with one run.
fn named(style: Option<&str>, run: Run) -> Block {
    Block::Paragraph(Paragraph {
        style: style.map(|id| Redacted::new(id.to_owned())),
        inlines: vec![Inline::Run(run)],
        ..Paragraph::default()
    })
}

/// A style of `kind` under the id `id`, which is also its name.
fn style(id: &str, kind: WordStyleKind) -> WordStyle {
    WordStyle {
        id: id.to_owned(),
        name: id.to_owned(),
        kind,
        ..WordStyle::default()
    }
}

/// `PROSE-IO-143`, `PROSE-IO-144`, `PROSE-IO-146`: three styles the text
/// names write and read back whole. One is a paragraph style with its
/// format, one derives from it, and one is a text style. A heading that
/// names no style reads back with none.
#[test]
fn a_document_with_its_own_styles_reads_back_whole() {
    let document = WordDocument {
        styles: vec![
            WordStyle {
                based_on: Some("Fancy".to_owned()),
                ..style("Fancier", WordStyleKind::Paragraph)
            },
            WordStyle {
                paragraph: ParagraphFormat {
                    align: Some(Alignment::Center),
                    space_before: Some(PrintLength::<Pt>::new(6.0)),
                    ..ParagraphFormat::default()
                },
                run: RunFormat {
                    bold: Some(ambre_core::Weight::Bold),
                    ..RunFormat::default()
                },
                ..style("Fancy", WordStyleKind::Paragraph)
            },
            WordStyle {
                run: RunFormat {
                    italic: Some(ambre_core::Slant::Italic),
                    ..RunFormat::default()
                },
                ..style("Strong", WordStyleKind::Character)
            },
        ],
        body: vec![
            named(
                Some("Fancier"),
                Run {
                    style: Some(Redacted::new("Strong".to_owned())),
                    ..Run::plain("Part")
                },
            ),
            Block::Paragraph(Paragraph {
                role: ParagraphRole::Heading(Bounded::new(1).expect("a level")),
                inlines: vec![Inline::Run(Run::plain("Head"))],
                ..Paragraph::default()
            }),
        ],
        ..WordDocument::default()
    };
    let bytes = ambre_odt::write(&document).expect("writes");
    let decoded = ambre_odt::read(bytes.as_bytes()).expect("reads");
    assert_eq!(decoded.document, document.renumbered());
}

/// `PROSE-STYLE-034`, `PROSE-STYLE-038`: the next style a style names reads
/// back, and travels with it even when no paragraph names it.
#[test]
fn the_next_style_a_style_names_reads_back_with_it() {
    let document = WordDocument {
        styles: vec![
            style("Aside", WordStyleKind::Paragraph),
            WordStyle {
                next: Some("Aside".to_owned()),
                ..style("Lead", WordStyleKind::Paragraph)
            },
        ],
        body: vec![named(Some("Lead"), Run::plain("Lead"))],
        ..WordDocument::default()
    };
    let bytes = ambre_odt::write(&document).expect("writes");
    let decoded = ambre_odt::read(bytes.as_bytes()).expect("reads");
    assert_eq!(decoded.document, document.renumbered());
}

/// `PROSE-STYLE-036`: a style that numbers its paragraphs reads back with
/// the kind of that numbering.
#[test]
fn a_numbered_style_reads_back_with_its_numbering() {
    use ambre_docx::model::{ListKind, NumberFormat};
    let document = WordDocument {
        styles: vec![
            WordStyle {
                numbering: Some(ListKind::Bullet),
                ..style("Dots", WordStyleKind::Paragraph)
            },
            WordStyle {
                numbering: Some(ListKind::Numbered(NumberFormat::LowerLetter)),
                ..style("Steps", WordStyleKind::Paragraph)
            },
        ],
        body: vec![
            named(Some("Dots"), Run::plain("Dot")),
            named(Some("Steps"), Run::plain("Step")),
        ],
        ..WordDocument::default()
    };
    let bytes = ambre_odt::write(&document).expect("writes");
    let decoded = ambre_odt::read(bytes.as_bytes()).expect("reads");
    assert_eq!(decoded.document, document.renumbered());
}

/// `PROSE-STYLE-081`: a style id with a colon leaves under a name that is
/// an `NCName`, with the colon spelled `_3a_`. The style, the paragraph and
/// the run that name it read back under the id with its colon.
#[test]
fn a_style_id_with_a_colon_leaves_as_an_ncname_and_reads_back() {
    let document = WordDocument {
        styles: vec![
            style("u:lead", WordStyleKind::Paragraph),
            WordStyle {
                based_on: Some("u:lead".to_owned()),
                next: Some("u:lead".to_owned()),
                ..style("u:term", WordStyleKind::Paragraph)
            },
            style("u:word", WordStyleKind::Character),
        ],
        body: vec![named(
            Some("u:term"),
            Run {
                style: Some(Redacted::new("u:word".to_owned())),
                ..Run::plain("Term")
            },
        )],
        ..WordDocument::default()
    };
    let bytes = ambre_odt::write(&document).expect("writes");
    let mut package =
        ambre_opc::odf::open(bytes.as_bytes(), ambre_opc::odf::OdfType::TEXT).expect("opens");
    for part in ["styles.xml", "content.xml"] {
        let name = ambre_opc::PartName::new(part).expect("a part name");
        let xml = package.part(&name).expect("reads").expect("the part");
        let text = String::from_utf8_lossy(xml.as_bytes()).into_owned();
        assert!(!text.contains("style-name=\"u:"), "{part}");
        assert!(!text.contains("style:name=\"u:"), "{part}");
    }
    let decoded = ambre_odt::read(bytes.as_bytes()).expect("reads");
    let styles: Vec<(&str, Option<&str>, Option<&str>)> = decoded
        .document
        .styles
        .iter()
        .map(|s| (s.id.as_str(), s.based_on.as_deref(), s.next.as_deref()))
        .collect();
    assert!(
        styles.contains(&("u:term", Some("u:lead"), Some("u:lead"))),
        "{styles:?}"
    );
    assert!(styles.iter().any(|(id, ..)| *id == "u:word"), "{styles:?}");
    let Some(Block::Paragraph(paragraph)) = decoded.document.body.first() else {
        panic!("a paragraph");
    };
    assert_eq!(paragraph.style.as_ref().map(|s| s.as_str()), Some("u:term"));
    let run = paragraph.inlines.iter().find_map(|inline| match inline {
        Inline::Run(run) => run.style.as_ref().map(|s| s.as_str().to_owned()),
        _ => None,
    });
    assert_eq!(run.as_deref(), Some("u:word"));
}

/// `PROSE-STYLE-037`: a style under the Word id of a role leaves under the
/// OpenDocument name of that role. It replaces the writer's own, and the
/// heading names it.
#[test]
fn a_style_in_the_place_of_a_role_takes_the_odf_name_of_the_role() {
    let document = WordDocument {
        styles: vec![WordStyle {
            paragraph: ParagraphFormat {
                space_after: Some(PrintLength::<Pt>::new(30.0)),
                ..ParagraphFormat::default()
            },
            ..style("Heading1", WordStyleKind::Paragraph)
        }],
        body: vec![Block::Paragraph(Paragraph {
            role: ParagraphRole::Heading(Bounded::new(1).expect("a level")),
            inlines: vec![Inline::Run(Run::plain("Head"))],
            ..Paragraph::default()
        })],
        ..WordDocument::default()
    };
    let bytes = ambre_odt::write(&document).expect("writes");
    let decoded = ambre_odt::read(bytes.as_bytes()).expect("reads");
    let ids: Vec<&str> = decoded
        .document
        .styles
        .iter()
        .map(|style| style.id.as_str())
        .collect();
    assert_eq!(ids, ["Heading_20_1"]);
    let named = decoded.document.body.first().and_then(|block| match block {
        Block::Paragraph(paragraph) => paragraph.style.as_ref().map(|s| s.as_str().to_owned()),
        Block::Table(_) => None,
    });
    assert_eq!(named.as_deref(), Some("Heading_20_1"));
}

/// `PROSE-IO-145`: a style the text names inside a note alone stays out of
/// the list, and the note's paragraph names none. The form keeps the runs of
/// a note alone.
#[test]
fn a_style_named_in_a_note_alone_stays_out_of_the_list() {
    let id = WordId::new(1);
    let document = WordDocument {
        styles: vec![style("Aside", WordStyleKind::Paragraph)],
        body: vec![Block::Paragraph(Paragraph {
            inlines: vec![
                Inline::Run(Run::plain("Body")),
                Inline::NoteCall(NoteKind::Footnote, id),
            ],
            ..Paragraph::default()
        })],
        footnotes: vec![Note {
            id,
            blocks: vec![named(Some("Aside"), Run::plain("Note"))],
        }],
        ..WordDocument::default()
    };
    let bytes = ambre_odt::write(&document).expect("writes");
    let decoded = ambre_odt::read(bytes.as_bytes()).expect("reads").document;
    assert!(decoded.styles.is_empty());
    let Some(Block::Paragraph(note)) = decoded.footnotes.first().and_then(|n| n.blocks.first())
    else {
        panic!("the note reads back");
    };
    assert_eq!(note.style, None);
}

/// `PROSE-IO-209`: LibreOffice holds a contextual spacing and the two spaces
/// as one value. The file repeats the space of the parent beside it, on a
/// style and on a paragraph, and the reader takes it off again.
#[test]
fn a_contextual_spacing_travels_with_the_spaces_it_derives() {
    let contextual = ParagraphFormat {
        contextual: Some(ambre_docx::model::ContextualSpacing::On),
        ..ParagraphFormat::default()
    };
    let nine = Some(PrintLength::<Pt>::new(9.0));
    let mut own = named(Some("Text"), Run::default());
    if let Block::Paragraph(paragraph) = &mut own {
        paragraph.format = contextual;
    }
    let document = WordDocument {
        styles: vec![
            WordStyle {
                based_on: Some("Text".to_owned()),
                paragraph: contextual,
                ..style("Item", WordStyleKind::Paragraph)
            },
            WordStyle {
                paragraph: ParagraphFormat {
                    space_after: nine,
                    ..ParagraphFormat::default()
                },
                ..style("Text", WordStyleKind::Paragraph)
            },
        ],
        body: vec![named(Some("Item"), Run::default()), own],
        ..WordDocument::default()
    };
    let bytes = ambre_odt::write(&document).expect("writes");
    let mut package =
        ambre_opc::odf::open(bytes.as_bytes(), ambre_opc::odf::OdfType::TEXT).expect("a package");
    for part in ["styles.xml", "content.xml"] {
        let name = ambre_opc::PartName::new(part).expect("a part name");
        let xml = package.part(&name).expect("reads").expect("the part");
        let xml = String::from_utf8_lossy(xml.as_ref()).into_owned();
        assert!(
            xml.contains(r#"fo:margin-bottom="9pt" style:contextual-spacing="true""#),
            "{part}: {xml}"
        );
    }
    let again = ambre_odt::read(bytes.as_bytes()).expect("reads").document;
    assert_eq!(again.styles[0].paragraph, contextual);
    let Block::Paragraph(own) = &again.body[1] else {
        panic!("a paragraph");
    };
    assert_eq!(own.format, contextual);
}

/// `PROSE-IO-210`: each level of a list is written with its step and its
/// bullet, in Word and in OpenDocument. LibreOffice sets a level of no indent
/// flush. Both readers take the step and the bullet of a level off again.
#[test]
fn each_level_of_a_list_is_written_with_its_step_and_its_bullet() {
    use ambre_core::Bounded;
    use ambre_docx::model::{
        ListDepth, ListKind, ListMembership, MarkerText, NumberFormat, WordId,
    };
    let boxed = Some(MarkerText {
        before: Some('\u{2610}'),
        after: None,
    });
    let item = |list, level, kind, marker| {
        Block::Paragraph(Paragraph {
            list: Some(ListMembership {
                list: WordId::new(list),
                level: Bounded::<ListDepth>::saturating_from(level),
                kind,
                marker,
            }),
            inlines: vec![Inline::Run(Run::plain("item"))],
            ..Paragraph::default()
        })
    };
    let document = WordDocument {
        body: vec![
            item(1, 0, ListKind::Bullet, None),
            item(1, 1, ListKind::Bullet, None),
            item(1, 2, ListKind::Bullet, None),
            item(2, 0, ListKind::Numbered(NumberFormat::Decimal), None),
            item(2, 1, ListKind::Numbered(NumberFormat::LowerLetter), None),
            item(3, 1, ListKind::Bullet, boxed),
        ],
        ..WordDocument::default()
    };
    let part = |bytes: &[u8], name: &str, word: bool| {
        let name = ambre_opc::PartName::new(name).expect("a part name");
        let xml = if word {
            let mut package = ambre_opc::Package::open(bytes).expect("a package");
            package.part(&name).expect("reads").expect("the part")
        } else {
            let mut package =
                ambre_opc::odf::open(bytes, ambre_opc::odf::OdfType::TEXT).expect("a package");
            package.part(&name).expect("reads").expect("the part")
        };
        String::from_utf8_lossy(xml.as_ref()).into_owned()
    };

    let odt = ambre_odt::write(&document).expect("writes");
    let xml = part(odt.as_bytes(), "content.xml", false);
    for (left, bullet) in [
        ("22pt", '\u{2022}'),
        ("44pt", '\u{25E6}'),
        ("66pt", '\u{25AA}'),
    ] {
        let level = format!(
            "text:bullet-char=\"{bullet}\"><style:list-level-properties \
             text:list-level-position-and-space-mode=\"label-alignment\">\
             <style:list-level-label-alignment text:label-followed-by=\"listtab\" \
             text:list-tab-stop-position=\"{left}\" fo:text-indent=\"-22pt\" \
             fo:margin-left=\"{left}\"/>"
        );
        assert!(xml.contains(&level), "{left}: {xml}");
    }
    let word = ambre_docx::write(&document).expect("writes");
    let xml = part(word.as_bytes(), "word/numbering.xml", true);
    for (left, bullet) in [
        ("440", '\u{2022}'),
        ("880", '\u{25E6}'),
        ("1320", '\u{25AA}'),
    ] {
        let level = format!(
            "<w:lvlText w:val=\"{bullet}\"/><w:lvlJc w:val=\"left\"/><w:pPr>\
             <w:ind w:left=\"{left}\" w:hanging=\"440\"/>"
        );
        assert!(xml.contains(&level), "{left}: {xml}");
    }

    for again in [
        ambre_odt::read(odt.as_bytes()).expect("reads").document,
        ambre_docx::read(word.as_bytes()).expect("reads").document,
    ] {
        assert_eq!(again.body.len(), document.body.len());
        for (read, left) in again.body.iter().zip(&document.body) {
            let (Block::Paragraph(read), Block::Paragraph(left)) = (read, left) else {
                panic!("a paragraph");
            };
            let place = |p: &Paragraph| p.list.map(|l| (l.level, l.kind, l.marker));
            assert_eq!(place(read), place(left));
            assert_eq!(read.format, ParagraphFormat::default());
        }
    }
}
