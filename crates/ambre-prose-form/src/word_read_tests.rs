use super::*;
use ambre_docx::model::Comment;

fn comment(id: u32, parent: Option<u32>) -> Comment {
    Comment {
        id: WordId::new(id),
        author: String::new(),
        date: None,
        paragraphs: Vec::new(),
        parent: parent.map(WordId::new),
        state: CommentState::Open,
    }
}

fn text(text: &str) -> Inline {
    Inline::Run(Run {
        text: text.to_owned(),
        ..Run::default()
    })
}

/// `W304`: thousands of threads are opened and never closed. Each run
/// holds at most the bound of open threads, and the report names the
/// starts past it.
#[test]
fn threads_left_open_are_bounded_per_run() {
    let threads: u32 = 2_000;
    let mut inlines: Vec<Inline> = (0..threads)
        .map(|id| Inline::CommentStart(WordId::new(id)))
        .collect();
    inlines.extend((0..2_000).map(|_| text("a")));
    let document = WordDocument {
        body: vec![Block::Paragraph(Paragraph {
            inlines,
            ..Paragraph::default()
        })],
        comments: (0..threads).map(|id| comment(id, None)).collect(),
        ..WordDocument::default()
    };
    let (ir, report) = read_document(&document, &WordReport::default(), &Zone::utc());
    let bound = usize::try_from(MAX_OPEN_THREADS.get()).expect("fits");
    let Some(IrBlock::Paragraph { runs, .. }) = ir.blocks.first() else {
        panic!("a paragraph");
    };
    assert!(!runs.is_empty());
    assert!(runs.iter().all(|run| run.comments.len() <= bound));
    assert_eq!(
        report
            .count(
                FormConstruct::Feature(UnsupportedFeature::Comment),
                FormOutcome::Approximated
            )
            .get(),
        threads - MAX_OPEN_THREADS.get()
    );
}

/// `W305`: a chain of replies, each the child of the one before, joins
/// one thread, each comment climbed once.
#[test]
fn a_long_chain_of_replies_joins_one_thread() {
    let length: u32 = 100_000;
    let document = WordDocument {
        comments: (0..length)
            .map(|id| comment(id, id.checked_sub(1)))
            .collect(),
        ..WordDocument::default()
    };
    let (ir, _) = read_document(&document, &WordReport::default(), &Zone::utc());
    assert_eq!(ir.comments.len(), 1);
    assert_eq!(
        ir.comments.first().map(|thread| thread.replies.len()),
        Some(usize::try_from(length).expect("fits"))
    );
}

/// A loop of parents still ends, and opens one thread.
#[test]
fn a_loop_of_parents_opens_one_thread() {
    let document = WordDocument {
        comments: vec![
            comment(0, Some(2)),
            comment(1, Some(0)),
            comment(2, Some(1)),
        ],
        ..WordDocument::default()
    };
    let (ir, _) = read_document(&document, &WordReport::default(), &Zone::utc());
    assert_eq!(ir.comments.len(), 1);
}

/// `PROSE-IO-163`: a picture alone in a paragraph spaced 1.15 lines stands
/// on a line as Word for Windows lays it out. The line is the picture's
/// height plus what the spacing adds to one line of the paragraph's text. A
/// picture 27 pt high in Times New Roman 12 pt stands on a line of 29.07 pt.
/// Its room is 0.15 times 13.8 pt. A paragraph of single lines sets none.
#[test]
fn a_picture_line_takes_what_the_spacing_adds_to_a_line_of_text() {
    let picture = |line: Option<ambre_docx::model::LineSpacing>| {
        let image = ambre_docx::model::Image {
            description: ambre_core::Validated::default(),
            width: ambre_core::PrintLength::new(27.0),
            height: ambre_core::PrintLength::new(27.0),
            format: ambre_docx::model::ImageFormat::Png,
            bytes: ambre_core::Payload::new(vec![0_u8]),
            place: None,
            beside: None,
        };
        let document = WordDocument {
            default_run: ambre_docx::model::RunFormat {
                font: Some("Times New Roman".to_owned()),
                size: ambre_core::FontSize::new(12.0),
                ..ambre_docx::model::RunFormat::default()
            },
            body: vec![Block::Paragraph(Paragraph {
                format: ambre_docx::model::ParagraphFormat {
                    line,
                    ..ambre_docx::model::ParagraphFormat::default()
                },
                inlines: vec![Inline::Image(image)],
                ..Paragraph::default()
            })],
            ..WordDocument::default()
        };
        let (ir, _) = read_document(&document, &WordReport::default(), &Zone::utc());
        match ir.blocks.as_slice() {
            [IrBlock::Image(image)] => image.room.get(),
            other => panic!("a picture alone, not {other:?}"),
        }
    };
    let spaced = picture(Some(ambre_docx::model::LineSpacing::Auto(
        ambre_core::PrintLength::new(13.8),
    )));
    assert!(
        (spaced - 13.8 * 0.15).abs() < 0.03,
        "the room is {spaced} pt"
    );
    assert!(picture(None).abs() < 0.01);
}

/// `PROSE-IO-169`: a footnote keeps the format of its paragraph, and an
/// empty paragraph that ends it stands below it as the line Word draws.
#[test]
fn a_footnote_keeps_its_paragraph_format_and_its_paragraphs() {
    let id = WordId::new(1);
    let indented = ambre_docx::model::ParagraphFormat {
        indent_first: Some(ambre_core::PrintLength::new(28.35)),
        ..ambre_docx::model::ParagraphFormat::default()
    };
    // The note's paragraph takes its indent from its style: the note keeps
    // it, since no named style of the document carries a note.
    let document = WordDocument {
        default_run: ambre_docx::model::RunFormat {
            font: Some("Times New Roman".to_owned()),
            size: ambre_core::FontSize::new(10.0),
            ..ambre_docx::model::RunFormat::default()
        },
        styles: vec![ambre_docx::model::WordStyle {
            id: "Note".to_owned(),
            name: "footnote text".to_owned(),
            kind: ambre_docx::model::WordStyleKind::Paragraph,
            paragraph: indented,
            ..ambre_docx::model::WordStyle::default()
        }],
        body: vec![Block::Paragraph(Paragraph {
            inlines: vec![
                text("Les chevaux."),
                Inline::NoteCall(NoteKind::Footnote, id),
            ],
            ..Paragraph::default()
        })],
        footnotes: vec![ambre_docx::model::Note {
            id,
            blocks: vec![
                Block::Paragraph(Paragraph {
                    style: Some(ambre_core::Redacted::new("Note".to_owned())),
                    inlines: vec![text("Une race unique.")],
                    ..Paragraph::default()
                }),
                Block::Paragraph(Paragraph::default()),
            ],
        }],
        ..WordDocument::default()
    };
    let (ir, _) = read_document(&document, &WordReport::default(), &Zone::utc());
    let note = ir.footnotes.first().expect("a note");
    assert_eq!(note.format.indent_first, indented.indent_first);
    let joined: String = note.runs.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(joined, "Une race unique.");
    // The empty paragraph that ends the note is a line of 10 pt below it.
    let after = note.format.space_after.expect("room below the note").get();
    assert!((after - 11.5).abs() < 0.05, "the room below is {after} pt");
}

/// `PROSE-IO-173`: a framed letter lands on the paragraph after it, its text
/// put back at the start. It keeps its place, lines, font and distance. A letter that no paragraph follows keeps its drop cap.
#[test]
fn a_framed_drop_cap_lands_on_the_paragraph_after_it() {
    use ambre_core::{FontFamily, PrintLength, Pt};
    use ambre_docx::model::{DropCap, DropCapLines, DropCapPosition, Placement};
    let cap = DropCap {
        position: DropCapPosition::InMargin,
        lines: ambre_core::Bounded::<DropCapLines>::of_u8::<4>(),
        font: Some(FontFamily::Serif),
        distance: PrintLength::<Pt>::new(6.0),
    };
    let framed = |letter: &str| {
        Block::Paragraph(Paragraph {
            placement: Placement::Framed,
            drop_cap: Some(cap.clone()),
            inlines: vec![Inline::Run(Run {
                text: letter.to_owned(),
                format: ambre_docx::model::RunFormat {
                    font: Some("Serif".to_owned()),
                    ..Default::default()
                },
                ..Run::default()
            })],
            ..Paragraph::default()
        })
    };
    let document = WordDocument {
        body: vec![
            framed("O"),
            Block::Paragraph(Paragraph {
                inlines: vec![text("nce upon a time")],
                ..Paragraph::default()
            }),
            framed("T"),
        ],
        ..WordDocument::default()
    };
    let (ir, _) = read_document(&document, &WordReport::default(), &Zone::utc());
    let [
        IrBlock::Paragraph { runs, drop_cap, .. },
        IrBlock::Paragraph {
            runs: last,
            drop_cap: kept,
            ..
        },
    ] = ir.blocks.as_slice()
    else {
        panic!("two paragraphs: {:?}", ir.blocks);
    };
    let text: String = runs.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(text, "Once upon a time");
    assert_eq!(drop_cap.as_ref(), Some(&cap));
    // The family is the drop cap's, never the letter's own.
    assert!(runs.iter().all(|run| run.look.font_family.is_none()));
    assert_eq!(last.first().map(|run| run.text.as_str()), Some("T"));
    assert_eq!(kept.as_ref(), Some(&cap));
}

/// `PROSE-IO-187`: a picture whose paragraph names an aligned style lands
/// with that alignment, as an OpenDocument reading leaves it on the style.
/// An alignment of the paragraph wins.
#[test]
fn a_picture_takes_the_alignment_of_the_style_of_its_paragraph() {
    for (own, lands) in [
        (None, IrImageAlign::Right),
        (Some(Alignment::Center), IrImageAlign::Center),
        (Some(Alignment::Start), IrImageAlign::Block),
    ] {
        let document = WordDocument {
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Image(ambre_docx::model::Image {
                    description: ambre_core::Validated::default(),
                    width: ambre_core::PrintLength::new(30.0),
                    height: ambre_core::PrintLength::new(15.0),
                    format: ambre_docx::model::ImageFormat::Png,
                    bytes: ambre_core::Payload::new(vec![0]),
                    place: None,
                    beside: None,
                })],
                style: Some(ambre_core::Redacted::new("Figure".to_owned())),
                align: own,
                ..Paragraph::default()
            })],
            styles: vec![ambre_docx::model::WordStyle {
                id: "Figure".into(),
                name: "Figure".into(),
                paragraph: ambre_docx::model::ParagraphFormat {
                    align: Some(Alignment::End),
                    ..ambre_docx::model::ParagraphFormat::default()
                },
                ..ambre_docx::model::WordStyle::default()
            }],
            ..WordDocument::default()
        };
        let (ir, _) = read_document(&document, &WordReport::default(), &Zone::utc());
        let [IrBlock::Image(image)] = &ir.blocks[..] else {
            panic!("one picture, got {:?}", ir.blocks);
        };
        assert_eq!(image.align, lands, "{own:?}");
    }
}
