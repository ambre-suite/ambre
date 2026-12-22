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
                    italic: ambre_core::Slant::Italic,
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
