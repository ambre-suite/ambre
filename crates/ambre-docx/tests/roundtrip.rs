//! The round trip over generated models: what the writer writes, the reader
//! reads back, ids numbered again (`PROSE-IO-073`).
//!
//! The oracle is the model itself: a document written then read equals the
//! document as `renumbered` numbers it, and nothing else.

#![cfg(not(target_arch = "wasm32"))]
#![expect(
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

mod support;

use ambre_core::Flag as _;
use ambre_core::{Bounded, FontSize, LinkUrl, Payload, PrintLength, Pt, Rgb};
use ambre_docx::floating::{Beside, Side};
use ambre_docx::model::{
    Alignment, Block, BreakKind, Comment, CommentState, GridSpan, HeadingDepth, Image, ImageFormat,
    Inline, Link, LinkTarget, ListDepth, ListKind, ListMembership, Margins, Note, NoteKind,
    NumberFormat, Orientation, PageNumbering, PageSetup, PageStart, Paragraph, ParagraphRole,
    Revision, RevisionKind, RowRole, Run, RunFormat, TabAlignment, TabLeader, TabStop, Table,
    TableCell, TableRow, VerticalMerge, VerticalPosition, WordDocument, WordId, WordSection,
};
use ambre_docx::{read, write};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;

/// Text a person types, XML's special characters and two scripts included.
/// A tab and a line end are inlines of their own, so no run holds one.
fn words() -> impl Strategy<Value = String> {
    "[a-zA-Z0-9 &<>\"'.,\u{e9}\u{4e2d}\u{1F600}]{1,12}"
}

fn author() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["Alice Martin", "Bob", "Zo\u{e9} <z@x>", ""]).prop_map(str::to_owned)
}

/// A date in whole seconds, as Word writes one: a wall time alone, or the
/// true instant beside it.
fn date() -> impl Strategy<Value = Option<ambre_docx::model::WordDate>> {
    let second = || (0_u64..4_000_000_000).prop_map(|s| ambre_core::Instant::new(s * 1000));
    option::of(prop_oneof![
        second().prop_map(ambre_docx::model::WordDate::Floating),
        (second(), second())
            .prop_map(|(utc, wall)| ambre_docx::model::WordDate::Zoned { utc, wall }),
    ])
}

/// A length a file spells in twips.
fn twips() -> impl Strategy<Value = PrintLength<Pt>> {
    (0_i32..20_000).prop_map(|t| PrintLength::new(t as f32 / 20.0))
}

fn color() -> impl Strategy<Value = Option<Rgb>> {
    option::of((0_u32..0x100_0000).prop_map(Rgb::from_bits))
}

fn format() -> impl Strategy<Value = RunFormat> {
    (
        (
            // Bold, regular over a bold style, or nothing said. The slant and
            // the two lines read alike.
            option::of(prop::sample::select(vec![
                ambre_core::Weight::Bold,
                ambre_core::Weight::Regular,
            ])),
            option::of(any::<bool>()),
            option::of(any::<bool>()),
            option::of(any::<bool>()),
            any::<bool>(),
        ),
        prop::sample::select(vec![
            VerticalPosition::Baseline,
            VerticalPosition::Superscript,
            VerticalPosition::Subscript,
        ]),
        option::of((2_u16..400).prop_map(|h| FontSize::new(f32::from(h) / 2.0).expect("a size"))),
        color(),
        color(),
        option::of(prop::sample::select(vec![
            "Arial",
            "Courier New",
            "Noto Serif",
        ])),
    )
        .prop_map(
            |((b, i, u, s, c), position, size, color, fill, font)| RunFormat {
                bold: b,
                italic: i.map(ambre_core::Slant::from_bool),
                underline: u.map(ambre_core::Underline::from_bool),
                strike: s.map(ambre_core::Strikethrough::from_bool),
                casing: ambre_core::Casing::from_bool(c),
                position,
                size,
                color,
                fill,
                font: font.map(str::to_owned),
            },
        )
}

fn run() -> impl Strategy<Value = Run> {
    (
        words(),
        format(),
        option::of((
            prop::sample::select(vec![RevisionKind::Insertion, RevisionKind::Deletion]),
            0_u32..50,
            author(),
            date(),
        )),
    )
        .prop_map(|(text, format, revision)| Run {
            text,
            format,
            style: None,
            revision: revision.map(|(kind, id, author, date)| Revision {
                kind,
                id: WordId::new(id),
                author,
                date,
            }),
        })
}

const fn side(left: bool) -> Side {
    if left { Side::Left } else { Side::Right }
}

fn image() -> impl Strategy<Value = Image> {
    (
        "[a-z ]{0,10}",
        1_u16..600,
        1_u16..600,
        prop::sample::select(vec![ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Gif]),
        vec(any::<u8>(), 0..64),
        prop::option::of((any::<bool>(), 0_u16..72)),
    )
        .prop_map(|(description, w, h, format, bytes, beside)| Image {
            description: ambre_core::Validated::new(description),
            width: PrintLength::new(f32::from(w)),
            height: PrintLength::new(f32::from(h)),
            format,
            bytes: Payload::new(bytes),
            // The side of the text beside it is the only place written.
            place: beside.map(|(left, _)| side(left).alignment()),
            beside: beside.map(|(left, distance)| Beside {
                side: side(left),
                distance: PrintLength::new(f32::from(distance)),
            }),
        })
}

fn inline() -> impl Strategy<Value = Inline> {
    prop_oneof![
        6 => run().prop_map(Inline::Run),
        1 => prop::sample::select(vec![BreakKind::Line, BreakKind::Page, BreakKind::Column])
            .prop_map(Inline::Break),
        1 => Just(Inline::Tab),
        1 => (
            prop_oneof![
                prop::sample::select(vec!["https://example.org/a?b=1&c=2", "mailto:x@y.z"])
                    .prop_map(|url| LinkTarget::External(LinkUrl::new(url.to_owned()))),
                "[A-Za-z_]{1,8}".prop_map(LinkTarget::Anchor),
            ],
            vec(run(), 1..3),
        )
            .prop_map(|(target, runs)| Inline::Link(Link { target, runs })),
        1 => image().prop_map(Inline::Image),
    ]
}

fn role() -> impl Strategy<Value = ParagraphRole> {
    prop_oneof![
        4 => Just(ParagraphRole::Body),
        2 => (1_u8..=9).prop_map(|l| ParagraphRole::Heading(
            Bounded::<HeadingDepth>::new(l).expect("a level")
        )),
        1 => Just(ParagraphRole::Title),
        1 => Just(ParagraphRole::Quote),
        1 => Just(ParagraphRole::Code),
    ]
}

/// The kind a list shows at a level. A list keeps one kind per level, as a
/// Word list definition does.
fn list_kind(list: u32, level: u8) -> ListKind {
    match (list + u32::from(level)) % 6 {
        0 => ListKind::Bullet,
        1 => ListKind::Numbered(NumberFormat::Decimal),
        2 => ListKind::Numbered(NumberFormat::LowerLetter),
        3 => ListKind::Numbered(NumberFormat::UpperLetter),
        4 => ListKind::Numbered(NumberFormat::LowerRoman),
        _ => ListKind::Numbered(NumberFormat::UpperRoman),
    }
}

fn paragraph() -> impl Strategy<Value = Paragraph> {
    (
        role(),
        option::of((1_u32..5, 0_u8..=8)),
        option::of(prop::sample::select(vec![
            Alignment::Start,
            Alignment::Center,
            Alignment::End,
            Alignment::Justified,
        ])),
        vec(inline(), 0..5),
        tabs(),
    )
        .prop_map(|(role, list, align, inlines, tabs)| Paragraph {
            role,
            style: None,
            list: list.map(|(list, level)| ListMembership {
                list: WordId::new(list),
                level: Bounded::<ListDepth>::new(level).expect("a level"),
                kind: list_kind(list, level),
                marker: None,
            }),
            align,
            tabs,
            inlines,
            // The writer sets no paragraph in a frame: a frame is read for
            // the height of a band alone.
            placement: ambre_docx::model::Placement::InFlow,
            drop_cap: None,
            format: Default::default(),
            mark: Default::default(),
        })
}

/// The tab stops of a paragraph, by position and one per position, as the
/// reader merges them.
fn tabs() -> impl Strategy<Value = Vec<TabStop>> {
    vec(
        (
            twips(),
            prop::sample::select(vec![
                TabAlignment::Left,
                TabAlignment::Center,
                TabAlignment::Right,
                TabAlignment::Decimal,
            ]),
            prop::sample::select(vec![
                TabLeader::None,
                TabLeader::Dotted,
                TabLeader::Dashed,
                TabLeader::Line,
            ]),
        ),
        0..4,
    )
    .prop_map(|stops| {
        let mut stops: Vec<TabStop> = stops
            .into_iter()
            .map(|(position, alignment, leader)| TabStop {
                position,
                alignment,
                leader,
            })
            .collect();
        stops.sort_by_key(TabStop::key);
        stops.dedup_by_key(|stop| stop.key());
        stops
    })
}

/// One edge of a cell, or none. Word spells a width in eighths of a point,
/// and a medium or a thick line as a single line of its width.
fn cell_edge() -> impl Strategy<Value = Option<ambre_docx::model::CellEdge>> {
    use ambre_core::BorderLine;
    option::of(
        (
            prop::sample::select(vec![
                BorderLine::Solid,
                BorderLine::Dashed,
                BorderLine::Dotted,
                BorderLine::Medium,
                BorderLine::Thick,
                BorderLine::Double,
            ]),
            1_u8..12,
            color(),
        )
            .prop_map(|(line, eighths, color)| ambre_docx::model::CellEdge {
                width: PrintLength::<Pt>::new(match line {
                    BorderLine::Medium => 1.5,
                    BorderLine::Thick => 2.25,
                    _ => f32::from(eighths) / 8.0,
                }),
                line,
                color,
            }),
    )
}

/// The four edges of a cell. A cell names each of them, so the style of
/// the table reaches none.
fn cell_border() -> impl Strategy<Value = ambre_docx::model::CellBorder> {
    (cell_edge(), cell_edge(), cell_edge(), cell_edge()).prop_map(|(top, left, bottom, right)| {
        ambre_docx::model::CellBorder {
            top,
            left,
            bottom,
            right,
        }
    })
}

fn table(cell: BoxedStrategy<Vec<Block>>) -> impl Strategy<Value = Table> {
    (
        vec(twips(), 0..4),
        vec(
            (
                prop::sample::select(vec![RowRole::Body, RowRole::Header]),
                prop::option::of((1_i32..20_000).prop_map(|t| PrintLength::new(t as f32 / 20.0))),
                any::<bool>(),
                vec(
                    (
                        1_u8..4,
                        prop::sample::select(vec![
                            VerticalMerge::None,
                            VerticalMerge::Restart,
                            VerticalMerge::Continue,
                        ]),
                        color(),
                        cell_border(),
                        cell,
                    ),
                    1..3,
                ),
            ),
            1..3,
        ),
        prop::sample::select(vec![
            ambre_docx::model::TablePlace::Left,
            ambre_docx::model::TablePlace::Centre,
            ambre_docx::model::TablePlace::Right,
        ]),
    )
        .prop_map(|(columns, rows, place)| Table {
            rules: ambre_docx::model::TableRules::Drawn,
            place,
            columns,
            rows: rows
                .into_iter()
                .map(|(role, min_height, cant_split, cells)| TableRow {
                    role,
                    min_height,
                    cant_split: ambre_docx::model::RowSplit::from_bool(cant_split),
                    cells: cells
                        .into_iter()
                        .map(|(span, merge, fill, border, blocks)| TableCell {
                            span: Bounded::<GridSpan>::new(span).expect("a span"),
                            merge,
                            fill,
                            border: Some(border),
                            blocks,
                        })
                        .collect(),
                })
                .collect(),
        })
}

/// Blocks a cell, a note or a band holds: a paragraph last, as Word
/// requires of a cell.
fn cell_blocks() -> BoxedStrategy<Vec<Block>> {
    (vec(paragraph(), 0..2), paragraph())
        .prop_map(|(mut first, last)| {
            first.push(last);
            first.into_iter().map(Block::Paragraph).collect()
        })
        .boxed()
}

fn blocks() -> impl Strategy<Value = Vec<Block>> {
    vec(
        prop_oneof![
            4 => paragraph().prop_map(Block::Paragraph),
            1 => table(cell_blocks()).prop_map(Block::Table),
        ],
        1..6,
    )
}

fn page() -> impl Strategy<Value = Option<PageSetup>> {
    option::of(
        (
            twips(),
            twips(),
            (twips(), twips(), twips(), twips()),
            prop::sample::select(vec![Orientation::Portrait, Orientation::Landscape]),
        )
            .prop_map(|(width, height, (top, bottom, left, right), orientation)| {
                PageSetup {
                    width,
                    height,
                    margins: Margins {
                        top,
                        bottom,
                        left,
                        right,
                    },
                    orientation,
                }
            }),
    )
}

fn comment_paragraph() -> impl Strategy<Value = Paragraph> {
    paragraph()
}

/// The sections past the first, a text of no block and a text that ends on a
/// table among them (`PROSE-IO-215`).
fn sections() -> impl Strategy<Value = Vec<WordSection>> {
    let numbers = option::of(0_i64..10_000).prop_map(|start| {
        start.map_or(PageNumbering::Continue, |start| {
            PageNumbering::From(Bounded::<PageStart>::saturating_from(start))
        })
    });
    let section = (
        page(),
        option::of(cell_blocks()),
        option::of(cell_blocks()),
        numbers,
        prop_oneof![Just(Vec::new()), cell_blocks()],
    )
        .prop_map(|(page, header, footer, numbers, body)| WordSection {
            page,
            header,
            footer,
            numbers,
            body,
        });
    vec(section, 0..4)
}

fn document() -> impl Strategy<Value = WordDocument> {
    (
        option::of("[A-Za-z][A-Za-z ]{0,10}"),
        page(),
        blocks(),
        option::of(cell_blocks()),
        option::of(cell_blocks()),
        vec((1_u32..1000, cell_blocks()), 0..3),
        vec((1_u32..1000, cell_blocks()), 0..3),
        vec(
            (
                author(),
                date(),
                vec(comment_paragraph(), 1..3),
                any::<bool>(),
                any::<bool>(),
            ),
            0..4,
        ),
        sections(),
    )
        .prop_map(
            |(title, page, mut body, header, footer, footnotes, endnotes, comments, sections)| {
                let footnotes = notes(footnotes);
                let endnotes = notes(endnotes);
                let comments: Vec<Comment> = comments
                    .into_iter()
                    .enumerate()
                    .map(
                        |(at, (author, date, paragraphs, reply, resolved))| Comment {
                            id: WordId::new(u32::try_from(at).expect("small") * 3 + 2),
                            author,
                            date,
                            paragraphs,
                            parent: (reply && at > 0).then(|| WordId::new(2)),
                            state: if resolved {
                                CommentState::Resolved
                            } else {
                                CommentState::Open
                            },
                        },
                    )
                    .collect();
                // Each note gets its call and each comment its anchor, in a
                // body paragraph.
                let mut calls: Vec<(Inline, Option<Inline>)> = footnotes
                    .iter()
                    .map(|n| (Inline::NoteCall(NoteKind::Footnote, n.id), None))
                    .chain(
                        endnotes
                            .iter()
                            .map(|n| (Inline::NoteCall(NoteKind::Endnote, n.id), None)),
                    )
                    .chain(
                        comments
                            .iter()
                            .map(|c| (Inline::CommentStart(c.id), Some(Inline::CommentEnd(c.id)))),
                    )
                    .collect();
                let mut at = 0;
                for block in &mut body {
                    if let Block::Paragraph(paragraph) = block {
                        for (open, close) in calls.drain(..) {
                            paragraph
                                .inlines
                                .insert(at.min(paragraph.inlines.len()), open);
                            if let Some(close) = close {
                                paragraph.inlines.push(close);
                            }
                            at += 1;
                        }
                    }
                }
                if !calls.is_empty() {
                    let mut paragraph = Paragraph::default();
                    for (open, close) in calls {
                        paragraph.inlines.push(open);
                        paragraph.inlines.extend(close);
                    }
                    body.push(Block::Paragraph(paragraph));
                }
                WordDocument {
                    title,
                    page,
                    body,
                    header,
                    footer,
                    sections,
                    footnotes,
                    endnotes,
                    comments,
                    ..WordDocument::default()
                }
            },
        )
}

/// Notes with distinct ids.
fn notes(notes: Vec<(u32, Vec<Block>)>) -> Vec<Note> {
    let mut seen = std::collections::BTreeSet::new();
    notes
        .into_iter()
        .filter(|(id, _)| seen.insert(*id))
        .map(|(id, blocks)| Note {
            id: WordId::new(id),
            blocks,
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// `PROSE-IO-073`: a document written then read is the document, ids
    /// numbered again. A margin too narrow for its band reads back wide
    /// enough to hold it, as Word ends the body short of the band. A
    /// second trip keeps it (`PROSE-IO-159`). Each section comes back on its
    /// own settings (`PROSE-IO-215`).
    #[test]
    fn a_written_document_reads_back_whole(document in document()) {
        let bytes = write(&document).expect("writes");
        let decoded = read(bytes.as_ref()).expect("reads");
        let mut expected = document.renumbered();
        let pages = |document: &WordDocument| {
            std::iter::once(document.page)
                .chain(document.sections.iter().map(|section| section.page))
                .collect::<Vec<_>>()
        };
        let read_pages = pages(&decoded.document);
        let written = std::iter::once(&mut expected.page)
            .chain(expected.sections.iter_mut().map(|section| &mut section.page));
        for (read, written) in read_pages.iter().zip(written) {
            if let (Some(read), Some(written)) = (read, written) {
                prop_assert!(read.margins.top >= written.margins.top);
                prop_assert!(read.margins.bottom >= written.margins.bottom);
                written.margins.top = read.margins.top;
                written.margins.bottom = read.margins.bottom;
            }
        }
        let again = read(write(&decoded.document).expect("writes").as_ref()).expect("reads");
        prop_assert_eq!(pages(&again.document), read_pages);
        prop_assert_eq!(support::styleless(decoded.document), support::styleless(expected));
        // The reader names a loss of nothing the writer writes.
        let carried_alone = decoded
            .report
            .entries()
            .iter()
            .all(|entry| entry.outcome == ambre_docx::Outcome::Carried);
        prop_assert!(carried_alone);
    }

    /// Numbering twice changes nothing, so the writer's output is fixed by
    /// the document alone.
    #[test]
    fn renumbering_is_idempotent(document in document()) {
        let once = document.renumbered();
        prop_assert_eq!(once.renumbered(), once.clone());
        prop_assert_eq!(write(&document).expect("writes"), write(&once).expect("writes"));
    }
}

/// A novel of 300 pages: 300 chapters' worth of paragraphs of some 400
/// words a page, with a heading every ten pages.
fn novel() -> WordDocument {
    let sentence = "The rain had stopped before the train reached the coast, and nobody spoke. ";
    let mut body = Vec::new();
    for page in 0..300_u32 {
        if page % 10 == 0 {
            body.push(Block::Paragraph(Paragraph {
                role: ParagraphRole::Heading(Bounded::<HeadingDepth>::MIN),
                inlines: vec![Inline::Run(Run::plain(format!(
                    "Chapter {}",
                    page / 10 + 1
                )))],
                ..Paragraph::default()
            }));
        }
        for _ in 0..4 {
            body.push(Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run::plain(sentence.repeat(7)))],
                ..Paragraph::default()
            }));
        }
    }
    WordDocument {
        body,
        ..WordDocument::default()
    }
}

/// A 300-page novel imports whole, under every bound of the package layer.
#[test]
fn a_three_hundred_page_novel_reads_whole() {
    let document = novel();
    let bytes = write(&document).expect("writes");
    let started = std::time::Instant::now();
    let decoded = read(bytes.as_ref()).expect("reads under the bounds");
    let elapsed = started.elapsed();
    assert_eq!(
        support::styleless(decoded.document),
        support::styleless(document.renumbered())
    );
    // A debug build on the host; the bench measures the release figure.
    assert!(elapsed.as_secs() < 30, "{elapsed:?}");
}

/// `PROSE-FEAT-342`: a tab inside a run is written as a tab element of
/// its own. Word then moves the text after it to a stop. It reads back as a
/// tab between two runs.
#[test]
fn a_tab_in_a_run_is_written_as_a_tab_element() {
    let document = WordDocument {
        body: vec![Block::Paragraph(Paragraph {
            inlines: vec![Inline::Run(Run::plain("a\tb"))],
            ..Paragraph::default()
        })],
        ..WordDocument::default()
    };
    let bytes = write(&document).expect("writes");
    let decoded = read(bytes.as_ref()).expect("reads");
    let Some(Block::Paragraph(paragraph)) = decoded.document.body.first() else {
        panic!("a paragraph reads back");
    };
    assert_eq!(
        paragraph.inlines,
        vec![
            Inline::Run(Run::plain("a")),
            Inline::Tab,
            Inline::Run(Run::plain("b")),
        ]
    );
}

/// `PROSE-IO-132`, `PROSE-IO-133`, `PROSE-STYLE-033`: the styles of a file
/// read back whole, with their parents, their next styles, their links and
/// the defaults. So does the style each paragraph and each run names.
#[test]
fn a_document_with_its_own_styles_reads_back_whole() {
    use ambre_core::Redacted;
    use ambre_docx::model::{KeepLines, KeepNext, ParagraphFormat, WordStyle, WordStyleKind};
    let pt = PrintLength::<Pt>::new;
    let named = |id: &str| Some(Redacted::new(id.to_owned()));
    let style = |id: &str, name: &str, kind| WordStyle {
        id: id.to_owned(),
        name: name.to_owned(),
        kind,
        ..WordStyle::default()
    };
    let fancy = WordStyle {
        based_on: Some("Normal".to_owned()),
        linked: Some("FancyChar".to_owned()),
        paragraph: ParagraphFormat {
            align: Some(Alignment::Center),
            indent_left: Some(pt(36.0)),
            indent_right: Some(pt(12.0)),
            indent_first: Some(pt(-18.0)),
            space_before: Some(pt(6.0)),
            space_after: Some(pt(12.0)),
            keep_next: Some(KeepNext::WithNext),
            keep_lines: Some(KeepLines::Split),
            widow_control: Some(ambre_docx::model::WidowControl::Off),
            contextual: Some(ambre_docx::model::ContextualSpacing::On),
            line: None,
        },
        run: RunFormat {
            size: FontSize::new(14.0),
            font: Some("Georgia".to_owned()),
            ..RunFormat::default()
        },
        ..style("Fancy", "Fancy Body", WordStyleKind::Paragraph)
    };
    let fancy_char = WordStyle {
        linked: Some("Fancy".to_owned()),
        run: RunFormat {
            italic: Some(ambre_core::Slant::Italic),
            color: Some(Rgb::from_bits(0x00_80_40)),
            ..RunFormat::default()
        },
        ..style("FancyChar", "Fancy Body Char", WordStyleKind::Character)
    };
    let heading = WordStyle {
        based_on: Some("Normal".to_owned()),
        // The paragraph after a heading takes the style of the body.
        next: Some("Fancy".to_owned()),
        paragraph: ParagraphFormat {
            keep_next: Some(KeepNext::WithNext),
            space_before: Some(pt(12.0)),
            ..ParagraphFormat::default()
        },
        run: RunFormat {
            bold: Some(ambre_core::Weight::Bold),
            size: FontSize::new(16.0),
            ..RunFormat::default()
        },
        ..style("Heading1", "heading 1", WordStyleKind::Paragraph)
    };
    let strong = WordStyle {
        run: RunFormat {
            bold: Some(ambre_core::Weight::Bold),
            ..RunFormat::default()
        },
        ..style("Strong", "Strong", WordStyleKind::Character)
    };
    let document = WordDocument {
        styles: vec![
            fancy,
            fancy_char,
            heading,
            // A `Normal` that sets nothing is the writer's own, which reads
            // back as no style; this one sets a field of its own.
            WordStyle {
                paragraph: ParagraphFormat {
                    space_after: Some(pt(10.0)),
                    ..ParagraphFormat::default()
                },
                ..style("Normal", "Normal", WordStyleKind::Paragraph)
            },
            strong,
        ],
        default_run: RunFormat {
            size: FontSize::new(11.0),
            font: Some("Calibri".to_owned()),
            ..RunFormat::default()
        },
        default_paragraph: ParagraphFormat {
            space_after: Some(pt(8.0)),
            ..ParagraphFormat::default()
        },
        body: vec![
            Block::Paragraph(Paragraph {
                style: named("Fancy"),
                align: Some(Alignment::Center),
                inlines: vec![
                    // A run's format holds what its character style gives it,
                    // as the reader resolves it.
                    Inline::Run(Run {
                        style: named("FancyChar"),
                        format: RunFormat {
                            italic: Some(ambre_core::Slant::Italic),
                            color: Some(Rgb::from_bits(0x00_80_40)),
                            ..RunFormat::default()
                        },
                        ..Run::plain("styled")
                    }),
                    Inline::Run(Run {
                        style: named("Strong"),
                        format: RunFormat {
                            bold: Some(ambre_core::Weight::Bold),
                            ..RunFormat::default()
                        },
                        ..Run::plain(" strong")
                    }),
                ],
                ..Paragraph::default()
            }),
            Block::Paragraph(Paragraph {
                role: ParagraphRole::Heading(Bounded::new(1).expect("a level")),
                style: named("Heading1"),
                inlines: vec![Inline::Run(Run::plain("Title"))],
                ..Paragraph::default()
            }),
        ],
        ..WordDocument::default()
    };
    let decoded = read(write(&document).expect("writes").as_ref()).expect("reads");
    assert_eq!(decoded.document, document.renumbered());
}

/// `PROSE-IO-133`, `PROSE-IO-135`: in a file that defines its own styles, a
/// paragraph that names none names the style of its role. The writer defines
/// that style as for a file with none. So the paragraph reads back as it
/// left, a heading with no style of the file.
#[test]
fn a_paragraph_without_a_style_names_the_style_of_its_role() {
    use ambre_docx::model::{WordStyle, WordStyleKind};
    let document = WordDocument {
        styles: vec![WordStyle {
            id: "Fancy".to_owned(),
            name: "Fancy Body".to_owned(),
            kind: WordStyleKind::Paragraph,
            ..WordStyle::default()
        }],
        body: vec![Block::Paragraph(Paragraph {
            role: ParagraphRole::Heading(Bounded::new(2).expect("a level")),
            inlines: vec![Inline::Run(Run::plain("Part"))],
            ..Paragraph::default()
        })],
        ..WordDocument::default()
    };
    let decoded = read(write(&document).expect("writes").as_ref()).expect("reads");
    assert_eq!(decoded.document, document.renumbered());
}

/// `PROSE-IO-135`: a document with no style of its own reads back with none,
/// though the writer gives its roles their styles.
#[test]
fn the_styles_of_the_roles_read_back_as_no_style() {
    let document = WordDocument {
        body: vec![Block::Paragraph(Paragraph {
            role: ParagraphRole::Heading(Bounded::new(1).expect("a level")),
            inlines: vec![Inline::Run(Run::plain("Part"))],
            ..Paragraph::default()
        })],
        ..WordDocument::default()
    };
    let decoded = read(write(&document).expect("writes").as_ref()).expect("reads");
    assert!(decoded.document.styles.is_empty());
    assert_eq!(decoded.document, document.renumbered());
}

/// `PROSE-IO-133`: a heading under a style of the file that names no level
/// reads back as a heading of its level.
#[test]
fn a_heading_under_a_style_of_the_file_keeps_its_level() {
    use ambre_docx::model::{WordStyle, WordStyleKind};
    let document = WordDocument {
        styles: vec![WordStyle {
            id: "Chapter".to_owned(),
            name: "Chapter".to_owned(),
            kind: WordStyleKind::Paragraph,
            ..WordStyle::default()
        }],
        body: vec![Block::Paragraph(Paragraph {
            role: ParagraphRole::Heading(Bounded::new(3).expect("a level")),
            style: Some(ambre_core::Redacted::new("Chapter".to_owned())),
            inlines: vec![Inline::Run(Run::plain("Part"))],
            ..Paragraph::default()
        })],
        ..WordDocument::default()
    };
    let decoded = read(write(&document).expect("writes").as_ref()).expect("reads");
    assert_eq!(decoded.document, document.renumbered());
}

/// `PROSE-IO-142`: a style of the document holds the id of a role. A
/// heading of that role that names no style reads back with none, at its
/// level. The style of the file stays as it was.
#[test]
fn a_role_whose_id_the_file_holds_reads_back_as_no_style() {
    use ambre_docx::model::{WordStyle, WordStyleKind};
    let document = WordDocument {
        styles: vec![WordStyle {
            id: "Heading2".to_owned(),
            name: "heading 2".to_owned(),
            kind: WordStyleKind::Paragraph,
            ..WordStyle::default()
        }],
        body: vec![Block::Paragraph(Paragraph {
            role: ParagraphRole::Heading(Bounded::new(2).expect("a level")),
            inlines: vec![Inline::Run(Run::plain("Part"))],
            ..Paragraph::default()
        })],
        ..WordDocument::default()
    };
    let decoded = read(write(&document).expect("writes").as_ref()).expect("reads");
    assert_eq!(decoded.document, document.renumbered());
}

/// A document that names no style takes those of the writer. The size, the
/// space and the line it sets for all its text stand in their defaults, and
/// each reads back alone.
#[test]
fn the_defaults_of_a_document_with_no_style_read_back() {
    use ambre_docx::model::{LineSpacing, ParagraphFormat};
    let pt = PrintLength::<Pt>::new;
    let defaults = [
        (FontSize::new(14.0), Some(pt(0.0)), None),
        (None, Some(pt(0.0)), Some(LineSpacing::Auto(pt(18.0)))),
        (FontSize::new(9.0), None, None),
    ];
    for (size, space_after, line) in defaults {
        let document = WordDocument {
            default_run: RunFormat {
                size,
                ..RunFormat::default()
            },
            default_paragraph: ParagraphFormat {
                space_after,
                line,
                ..ParagraphFormat::default()
            },
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run::plain("One."))],
                ..Paragraph::default()
            })],
            ..WordDocument::default()
        };
        let bytes = write(&document).expect("the file is written");
        let read = read(bytes.as_ref()).expect("the file reads").document;
        assert_eq!(read.default_run, document.default_run);
        assert_eq!(read.default_paragraph, document.default_paragraph);
        assert_eq!(read.body, document.body);
    }
}
