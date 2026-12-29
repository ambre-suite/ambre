use super::*;
use crate::word_read::read_document;
use crate::{
    FootnoteCall, FormConstruct as ProseConstruct, FormOutcome as Outcome, HeadingLevel, IrComment,
    IrFootnote, IrMeta, IrReply, IrSuggestion, IrTableCell, IrTableRow, Merging, Referencing,
    StoredLevel,
};
use ambre_core::{
    Authored, DisplayName, Instant, LinkUrl, Ordinal, Slant, Strikethrough, Underline, Validated,
};

fn name(text: &str) -> Option<Validated<DisplayName>> {
    Some(Validated::<DisplayName>::parse(text).expect("a display name"))
}

/// A whole second: Word dates carry no millisecond.
fn at(seconds: u64) -> Instant<Authored> {
    Instant::<Authored>::new(seconds * 1000)
}

fn para(runs: Vec<IrRun>) -> IrBlock {
    IrBlock::Paragraph {
        style: None,
        tabs: Vec::new(),
        styled: OwnStyle::Plain,
        runs,
        format: Default::default(),
        drop_cap: None,
    }
}

fn thread(at: usize) -> Pos<IrThread> {
    Pos::<IrThread>::from_usize(at)
}

fn change(at: usize) -> Pos<IrChange> {
    Pos::<IrChange>::from_usize(at)
}

/// Every structure the form holds that Word holds too, once each.
fn representable() -> ProseIr {
    let item = |style, text: &str, children| IrBlock::ListItem {
        style,
        runs: vec![IrRun::plain(text)],
        children,
        format: Default::default(),
        marker: Default::default(),
        paragraph_style: None,
    };
    ProseIr {
        meta: IrMeta {
            title: Some("Report".to_owned()),
            paged: Paging::Paged,
            bands: Banding::Bare,
            page: None,
            header: None,
            footer: None,
        },
        blocks: vec![
            IrBlock::Heading {
                style: None,
                level: StoredLevel::of(HeadingLevel::H1),
                runs: vec![IrRun::plain("Title")],
                format: Default::default(),
            },
            para(vec![
                IrRun::plain("plain "),
                IrRun {
                    bold: Some(ambre_core::Weight::Bold),
                    italic: Some(Slant::Italic),
                    ..IrRun::plain("strong")
                },
                IrRun {
                    underline: Some(Underline::Underlined),
                    strikethrough: Some(Strikethrough::Struck),
                    ..IrRun::plain("marked")
                },
                IrRun {
                    superscript: Superscript::Raised,
                    ..IrRun::plain("2")
                },
                IrRun {
                    subscript: Subscript::Lowered,
                    ..IrRun::plain("i")
                },
                IrRun {
                    link: Some(LinkUrl::new("https://example.org/a?b=1&c=2".to_owned())),
                    ..IrRun::plain("a link")
                },
                IrRun {
                    footnote_ref: Some(Ordinal::<FootnoteCall>::FIRST),
                    ..IrRun::plain("noted")
                },
            ]),
            para(vec![
                IrRun::plain("Hello "),
                IrRun {
                    comments: vec![thread(0)],
                    ..IrRun::plain("world")
                },
                IrRun {
                    comments: vec![thread(0), thread(1)],
                    insertion: Some(change(0)),
                    ..IrRun::plain(" new")
                },
                IrRun {
                    deletion: Some(change(1)),
                    ..IrRun::plain(" old")
                },
            ]),
            item(
                IrListStyle::Bullet,
                "one",
                vec![item(
                    IrListStyle::Ordered(IrOrderedStyle::LowerRoman),
                    "one.i",
                    Vec::new(),
                )],
            ),
            item(IrListStyle::Bullet, "two", Vec::new()),
            IrBlock::Table {
                columns: Vec::new(),
                rules: ambre_docx::model::TableRules::Drawn,
                place: ambre_docx::model::TablePlace::Left,
                merged: Merging::Unmerged,
                rows: vec![IrTableRow {
                    role: ambre_docx::model::RowRole::Body,
                    min_height: None,
                    cant_split: crate::RowSplit::Splits,
                    cells: vec![
                        IrTableCell {
                            fill: None,
                            border: Some(grid_line()),
                            styled: OwnStyle::Plain,
                            blocks: vec![para(vec![IrRun::plain("a")])],
                        },
                        IrTableCell {
                            fill: None,
                            border: Some(grid_line()),
                            styled: OwnStyle::Plain,
                            blocks: vec![para(vec![IrRun::plain("b")])],
                        },
                    ],
                }],
            },
            IrBlock::CodeBlock {
                lang: None,
                text: "let x = 1;\nlet y = 2;".to_owned(),
            },
            IrBlock::PageBreak,
            IrBlock::Heading {
                style: None,
                level: StoredLevel::from_stored(9),
                runs: vec![IrRun::plain("Deep")],
                format: Default::default(),
            },
        ],
        footnotes: vec![IrFootnote {
            ordinal: Ordinal::<FootnoteCall>::FIRST,
            runs: vec![IrRun::plain("The note.")],
            format: ambre_docx::model::ParagraphFormat::default(),
        }],
        comments: vec![
            IrComment {
                resolved: ThreadState::Open,
                replies: vec![
                    IrReply {
                        author: name("Ada"),
                        created_at: Some(at(1_700_000_000)),
                        text: "Check this.\nTwice.".to_owned(),
                    },
                    IrReply {
                        author: name("Bob"),
                        created_at: Some(at(1_700_000_060)),
                        text: "Done.".to_owned(),
                    },
                ],
            },
            IrComment {
                resolved: ThreadState::Resolved,
                replies: vec![IrReply {
                    author: None,
                    created_at: Some(at(1_700_000_120)),
                    text: "Closed.".to_owned(),
                }],
            },
        ],
        suggestions: vec![
            IrSuggestion {
                kind: SuggestionKind::Insertion,
                author: name("Bob"),
                date: Some(at(1_700_000_180)),
            },
            IrSuggestion {
                kind: SuggestionKind::Deletion,
                author: name("Eve"),
                date: None,
            },
        ],
        styles: crate::IrStyles::default(),
    }
}

/// The four edges a cell of a ruled table reads back with: the thin line
/// of Word's grid, in its automatic colour.
fn grid_line() -> crate::CellBorder {
    crate::CellBorder::uniform(crate::CellEdge {
        width: ambre_core::PrintLength::new(0.5),
        line: ambre_core::BorderLine::Solid,
        color: None,
    })
}

/// The form a Word package of `ir` reads back as, through the codec,
/// and the report of the export.
fn round_trip(ir: &ProseIr) -> (ProseIr, FormReport) {
    let (document, exported) = write(ir, &Zone::utc());
    let bytes = ambre_docx::write(&document).expect("the model writes");
    let decoded = ambre_docx::read(bytes.as_bytes()).expect("the package reads");
    let (back, _) = read_document(&decoded.document, &decoded.report, &Zone::utc());
    (back, exported)
}

/// `PROSE-IO-014`: every structure Word holds comes back as it left.
/// That is the marks, the link, the nested list, the table, the code
/// block, the break and the note. It is also the threads, the
/// suggestions and their authors. The one loss is the page, which Word
/// gets as A4, and the report names it.
#[test]
fn a_word_round_trip_keeps_every_structure_word_holds() {
    let ir = representable();
    let (mut back, report) = round_trip(&ir);
    // The page comes back as the A4 Word was given.
    let page = back.meta.page.take().expect("the page comes back");
    assert!((page.width.get() - 595.3).abs() < 0.1 && (page.height.get() - 841.9).abs() < 0.1);
    assert_eq!(back, ir);
    assert_eq!(report.entries().len(), 1, "{report:?}");
    assert_eq!(
        report
            .count(
                ProseConstruct::Feature(UnsupportedFeature::PageFormat),
                Outcome::Approximated
            )
            .get(),
        1
    );
}

/// `PROSE-IO-117`: a numbered list right after a bulleted one, and the
/// reverse, each come back with its own kind. Found by the round trip of
/// `pandoc/lists.docx` through Prose: the two lists shared one Word list,
/// which holds one kind per level.
#[test]
fn two_lists_of_two_kinds_side_by_side_keep_their_kinds() {
    let item = |style, text: &str, children| IrBlock::ListItem {
        style,
        runs: vec![IrRun::plain(text)],
        children,
        format: Default::default(),
        marker: Default::default(),
        paragraph_style: None,
    };
    let decimal = IrListStyle::Ordered(IrOrderedStyle::Decimal);
    let ir = ProseIr {
        blocks: vec![
            item(decimal, "one", vec![item(IrListStyle::Bullet, "a", vec![])]),
            item(IrListStyle::Bullet, "two", vec![item(decimal, "b", vec![])]),
            item(decimal, "three", vec![]),
        ],
        ..ProseIr::default()
    };
    let (back, _) = round_trip(&ir);
    assert_eq!(back.blocks, ir.blocks);
}

/// `PROSE-IO-014`: what Word cannot hold is named once each, with what
/// the writer did with it.
#[test]
fn what_word_lacks_is_reported_once_each() {
    let ir = ProseIr {
        meta: IrMeta {
            title: None,
            paged: Paging::Flow,
            bands: Banding::Banded,
            page: None,
            header: None,
            footer: None,
        },
        blocks: vec![
            IrBlock::Paragraph {
                style: None,
                tabs: Vec::new(),
                styled: OwnStyle::Styled,
                runs: vec![IrRun {
                    styled: OwnStyle::Styled,
                    cross_ref: Referencing::Reference,
                    ..IrRun::plain("x")
                }],
                format: Default::default(),
                drop_cap: None,
            },
            IrBlock::CodeBlock {
                lang: Some(
                    Validated::<crate::CodeLang>::parse("rust".to_owned()).expect("a language"),
                ),
                text: "fn f() {}".to_owned(),
            },
            // A picture with no bytes is a placeholder, approximated.
            IrBlock::Image(Box::new(crate::IrImage {
                alt: ambre_core::Validated::new("a cat"),
                ..crate::IrImage::default()
            })),
            IrBlock::HRule,
            IrBlock::Toc,
        ],
        ..ProseIr::default()
    };
    let (_, report) = write(&ir, &Zone::utc());
    for feature in [
        UnsupportedFeature::HeaderAndFooter,
        UnsupportedFeature::ParagraphFormatting,
        UnsupportedFeature::Styling,
        UnsupportedFeature::CrossReference,
        UnsupportedFeature::CodeLanguage,
        UnsupportedFeature::HorizontalRule,
        UnsupportedFeature::TableOfContents,
    ] {
        assert_eq!(
            report
                .count(ProseConstruct::Feature(feature), Outcome::Dropped)
                .get(),
            1,
            "{feature:?} in {report:?}"
        );
    }
    assert_eq!(
        report
            .count(
                ProseConstruct::Feature(UnsupportedFeature::PictureMissing),
                Outcome::Approximated
            )
            .get(),
        1
    );
    assert_eq!(report.entries().len(), 8);
}

/// `PROSE-IO-211`: a to-do item leaves under a bullet that is its box, and a
/// bullet that is a box comes back as a to-do item. The boxes stand in lists
/// of their own, so the numbers around them count on, and nothing nests
/// elsewhere. An item keeps the format it names.
#[test]
fn a_box_travels_as_the_bullet_of_its_item() {
    let item = |style, text: &str, children| IrBlock::ListItem {
        style,
        runs: vec![IrRun::plain(text)],
        children,
        format: Default::default(),
        marker: None,
        paragraph_style: None,
    };
    let number = IrListStyle::Ordered(IrOrderedStyle::Decimal);
    let (open, done) = (
        IrListStyle::Todo(crate::TodoMark::Open),
        IrListStyle::Todo(crate::TodoMark::Done),
    );
    let mut placed = item(IrListStyle::Bullet, "placed", Vec::new());
    if let IrBlock::ListItem { format, .. } = &mut placed {
        format.indent_left = Some(PrintLength::new(50.0));
        format.indent_first = Some(PrintLength::new(-12.0));
        format.space_after = Some(PrintLength::new(3.0));
    }
    let ir = ProseIr {
        blocks: vec![
            item(
                number,
                "one",
                vec![
                    item(open, "to do", Vec::new()),
                    item(
                        done,
                        "done",
                        vec![item(IrListStyle::Bullet, "under", Vec::new())],
                    ),
                ],
            ),
            item(number, "two", vec![item(done, "done too", Vec::new())]),
            placed,
        ],
        ..ProseIr::default()
    };
    let (document, _) = write(&ir, &Zone::utc());
    let lists: Vec<_> = document
        .body
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => paragraph.list,
            Block::Table(_) => None,
        })
        .map(|list| (list.list, list.marker.and_then(|marker| marker.before)))
        .collect();
    assert_eq!(lists[0].0, lists[4].0, "the numbers count on");
    assert_eq!(lists[1].1, Some('\u{2610}'));
    assert_eq!(lists[2].1, Some('\u{2611}'));
    assert_ne!(lists[1].0, lists[2].0, "a level draws one bullet");
    assert_eq!(
        lists[2].0, lists[5].0,
        "one list holds the ticked boxes of a level"
    );
    let (back, _) = round_trip(&ir);
    assert_eq!(back.blocks, ir.blocks);
}

/// `PROSE-IO-212`: a number leaves in the list that counts it as the page
/// does. A second item under a child of another kind counts on. A run that a
/// bullet cuts starts again, and so does a run under another parent.
#[test]
fn a_number_leaves_in_the_list_that_counts_it() {
    let item = |style, children| IrBlock::ListItem {
        style,
        runs: vec![IrRun::plain("item")],
        children,
        format: Default::default(),
        marker: None,
        paragraph_style: None,
    };
    let number = IrListStyle::Ordered(IrOrderedStyle::Decimal);
    let bullet = IrListStyle::Bullet;
    let open = IrListStyle::Todo(crate::TodoMark::Open);
    let blocks = vec![
        item(
            number,
            vec![item(number, Vec::new()), item(number, Vec::new())],
        ),
        item(
            number,
            vec![item(bullet, Vec::new()), item(number, Vec::new())],
        ),
        item(number, vec![item(number, Vec::new())]),
        item(bullet, Vec::new()),
        item(number, Vec::new()),
        item(open, vec![item(number, Vec::new())]),
        item(open, vec![item(number, Vec::new())]),
    ];
    let ir = ProseIr {
        blocks,
        ..ProseIr::default()
    };
    let (document, _) = write(&ir, &Zone::utc());
    // Count as Word counts: a level of a list starts again after a paragraph
    // of the same list at a shallower level.
    let mut counts: std::collections::BTreeMap<_, [u32; 9]> = Default::default();
    let mut kinds = std::collections::BTreeMap::new();
    let mut numbers = Vec::new();
    for block in &document.body {
        let Block::Paragraph(paragraph) = block else {
            panic!("an item is a paragraph");
        };
        let list = paragraph.list.expect("an item is in a list");
        let level = usize::from(list.level.get());
        let held = *kinds.entry((list.list, level)).or_insert(list.kind);
        assert_eq!(held, list.kind, "a level of a list draws one kind");
        let count = counts.entry(list.list).or_default();
        count[level + 1..].fill(0);
        count[level] += 1;
        numbers.push(match list.kind {
            ListKind::Numbered(_) => count[level],
            ListKind::Bullet => 0,
        });
    }
    assert_eq!(numbers, [1, 1, 2, 2, 0, 1, 3, 1, 0, 1, 0, 1, 0, 1]);
    assert_eq!(round_trip(&ir).0.blocks, ir.blocks);
}

/// `PROSE-IO-006`: a construct the writer emits as the nearest thing Word
/// holds is recorded as approximated. A to-do item is a bullet, inline
/// code a monospace run, and merged cells single cells. An item nested
/// past nine levels lands at the ninth.
#[test]
fn an_approximation_the_writer_emits_is_in_the_report() {
    let mut deep = IrBlock::ListItem {
        style: IrListStyle::Bullet,
        runs: vec![IrRun::plain("deepest")],
        children: Vec::new(),
        format: Default::default(),
        marker: Default::default(),
        paragraph_style: None,
    };
    for _ in 0..10 {
        deep = IrBlock::ListItem {
            style: IrListStyle::Bullet,
            runs: vec![IrRun::plain("level")],
            children: vec![deep],
            format: Default::default(),
            marker: Default::default(),
            paragraph_style: None,
        };
    }
    let ir = ProseIr {
        blocks: vec![
            IrBlock::ListItem {
                style: IrListStyle::Todo(crate::TodoMark::Done),
                runs: vec![IrRun {
                    code: InlineCode::Code,
                    ..IrRun::plain("ship")
                }],
                children: Vec::new(),
                format: Default::default(),
                marker: Default::default(),
                paragraph_style: None,
            },
            IrBlock::Table {
                columns: Vec::new(),
                rules: ambre_docx::model::TableRules::Drawn,
                place: ambre_docx::model::TablePlace::Left,
                merged: Merging::Merged,
                rows: vec![IrTableRow {
                    role: ambre_docx::model::RowRole::Body,
                    min_height: None,
                    cant_split: crate::RowSplit::Splits,
                    cells: vec![IrTableCell::default()],
                }],
            },
            deep,
        ],
        ..ProseIr::default()
    };
    let (document, report) = write(&ir, &Zone::utc());
    let approximated = |feature| {
        report
            .count(ProseConstruct::Feature(feature), Outcome::Approximated)
            .get()
    };
    assert_eq!(approximated(UnsupportedFeature::TodoItem), 1);
    assert_eq!(approximated(UnsupportedFeature::InlineCode), 1);
    assert_eq!(approximated(UnsupportedFeature::MergedCells), 1);
    assert_eq!(approximated(UnsupportedFeature::ListDepth), 2);
    let Some(Block::Paragraph(todo)) = document.body.first() else {
        panic!("the to-do item leads the body");
    };
    assert_eq!(todo.list.map(|list| list.kind), Some(ListKind::Bullet));
    let Some(Inline::Run(run)) = todo.inlines.first() else {
        panic!("the item holds its run");
    };
    assert_eq!(run.format.font.as_deref(), Some(CODE_FONT));
}

/// Paris, two hours east of UTC in summer and one in winter.
fn paris() -> Zone {
    Zone::resolve(&crate::TimeZone::named("Europe/Paris").expect("a name")).expect("a zone")
}

fn one_comment(date: Option<WordDate>) -> WordDocument {
    WordDocument {
        comments: vec![Comment {
            id: WordId::new(0),
            author: "Ada".to_owned(),
            date,
            paragraphs: Vec::new(),
            parent: None,
            state: CommentState::Open,
        }],
        ..WordDocument::default()
    }
}

/// `PROSE-IO-084`: a date Word wrote as a wall time alone reads in the
/// session's zone, and the report names it approximated. A date that
/// carries its UTC instant reads as that instant, and names nothing.
#[test]
fn a_wall_time_reads_in_the_session_zone_and_is_reported() {
    let wall = Instant::<Authored>::new(1_462_810_380_000);
    let (ir, report) = read_document(
        &one_comment(Some(WordDate::Floating(wall))),
        &ambre_docx::WordReport::default(),
        &paris(),
    );
    assert_eq!(
        ir.comments[0].replies[0].created_at,
        Some(Instant::<Authored>::new(1_462_810_380_000 - 7_200_000))
    );
    let local = ProseConstruct::Word(ambre_docx::WordConstruct::LocalDate);
    assert_eq!(report.count(local, Outcome::Approximated).get(), 1);

    let utc = Instant::<Authored>::new(1_462_803_180_000);
    let (ir, report) = read_document(
        &one_comment(Some(WordDate::Zoned { utc, wall })),
        &ambre_docx::WordReport::default(),
        &paris(),
    );
    assert_eq!(ir.comments[0].replies[0].created_at, Some(utc));
    assert!(report.entries().is_empty());
}

/// `PROSE-IO-084`: the comments of a real Word file, read under
/// Europe/Paris, land at the instants Word showed in Paris. Its
/// `w:date` spells 16:13, summer time, so comment 0 is 14:13 UTC. The
/// oracle is that known instant, not a round trip.
#[test]
fn a_word_file_read_in_paris_dates_its_comments_at_their_instants() {
    let decoded = ambre_docx::read(include_bytes!(
        "../../ambre-docx/tests/fixtures/pandoc/comments.docx"
    ))
    .expect("the fixture reads");
    let (ir, report) = read_document(&decoded.document, &decoded.report, &paris());
    // 2016-05-09T14:13:00Z.
    assert_eq!(
        ir.comments[0].replies[0].created_at,
        Some(Instant::<Authored>::new(1_462_803_180_000))
    );
    let local = ProseConstruct::Word(ambre_docx::WordConstruct::LocalDate);
    assert!(report.count(local, Outcome::Approximated).get() > 0);
}

/// `PROSE-IO-085`: an export writes each date as its wall time in the
/// session's zone, with the `Z` Word expects. Its UTC instant goes in
/// `w16du:dateUtc`, the namespace declared.
#[test]
fn a_written_date_carries_its_wall_time_and_its_utc_instant() {
    let utc = Instant::<Authored>::new(1_462_803_180_000);
    let ir = ProseIr {
        blocks: vec![para(vec![IrRun {
            comments: vec![thread(0)],
            ..IrRun::plain("x")
        }])],
        comments: vec![IrComment {
            resolved: ThreadState::Open,
            replies: vec![IrReply {
                author: name("Ada"),
                created_at: Some(utc),
                text: "When?".to_owned(),
            }],
        }],
        ..ProseIr::default()
    };
    let (document, _) = write(&ir, &paris());
    assert_eq!(
        document.comments[0].date,
        Some(WordDate::Zoned {
            utc,
            wall: Instant::<Authored>::new(1_462_810_380_000),
        })
    );
    let bytes = ambre_docx::write(&document).expect("the model writes");
    let mut package = ambre_docx::opc::Package::open(bytes.as_bytes()).expect("the package opens");
    let part = ambre_docx::opc::PartName::new("word/comments.xml").expect("a name");
    let comments = package
        .part(&part)
        .expect("reads")
        .expect("a comments part");
    let text = String::from_utf8(comments.as_bytes().to_vec()).expect("UTF-8");
    assert!(text.contains("w:date=\"2016-05-09T16:13:00Z\""), "{text}");
    assert!(
        text.contains("w16du:dateUtc=\"2016-05-09T14:13:00Z\""),
        "{text}"
    );
    assert!(text.contains("xmlns:w16du="));
}

/// `PROSE-IO-134`: the named styles of a file cross the form and leave it as
/// they came. So does the style a paragraph, a heading and a run name.
#[test]
fn the_named_styles_of_a_file_cross_the_form() {
    use ambre_docx::model::{ParagraphFormat, RunFormat, WordStyle, WordStyleKind};
    let named = |id: &str| Some(ambre_core::Redacted::new(id.to_owned()));
    let style = |id: &str, kind| WordStyle {
        id: id.to_owned(),
        name: format!("{id} name"),
        kind,
        run: RunFormat {
            italic: Some(Slant::Italic),
            ..RunFormat::default()
        },
        ..WordStyle::default()
    };
    let ir = ProseIr {
        blocks: vec![
            IrBlock::Heading {
                style: named("Chapter"),
                level: StoredLevel::of(HeadingLevel::H1),
                runs: vec![IrRun::plain("Title")],
                format: Default::default(),
            },
            IrBlock::Paragraph {
                style: named("Fancy"),
                styled: OwnStyle::Plain,
                tabs: Vec::new(),
                runs: vec![IrRun {
                    style: named("Aside"),
                    italic: Some(Slant::Italic),
                    ..IrRun::plain("aside")
                }],
                format: Default::default(),
                drop_cap: None,
            },
        ],
        styles: crate::IrStyles {
            named: vec![
                style("Aside", WordStyleKind::Character),
                WordStyle {
                    based_on: Some("Fancy".to_owned()),
                    ..style("Chapter", WordStyleKind::Paragraph)
                },
                style("Fancy", WordStyleKind::Paragraph),
            ],
            default_run: RunFormat {
                font: Some("Georgia".to_owned()),
                ..RunFormat::default()
            },
            default_paragraph: ParagraphFormat::default(),
        },
        ..ProseIr::default()
    };
    let (back, _) = round_trip(&ir);
    assert_eq!(back.styles, ir.styles);
    assert_eq!(back.blocks, ir.blocks);
}

/// `PROSE-IO-148`: a target the host would not open, and one longer than a
/// copy writes, leave as their text alone. A `mailto:` link and a target at
/// the cap stay links. Word and OpenDocument both write this model.
#[test]
fn a_link_the_host_would_not_open_leaves_as_its_text() {
    let link = |url: &str, text: &str| IrRun {
        link: Some(LinkUrl::new(url.to_owned())),
        ..IrRun::plain(text)
    };
    let base = "https://example.org/";
    let max = crate::link::HREF_MAX.saturating_len().to_usize();
    let edge = format!("{base}{}", "a".repeat(max - base.len()));
    let long = format!("{edge}a");
    let ir = ProseIr {
        blocks: vec![para(vec![
            link("javascript:alert(1)", "run"),
            link(" file:///etc/passwd", "file"),
            link(&long, "long"),
            link("mailto:a@example.org", "mail"),
            link(&edge, "edge"),
        ])],
        ..ProseIr::default()
    };
    let (document, _) = write(&ir, &Zone::utc());
    let Some(ambre_docx::model::Block::Paragraph(paragraph)) = document.body.first() else {
        panic!("a paragraph");
    };
    let targets: Vec<&str> = paragraph
        .inlines
        .iter()
        .filter_map(|inline| match inline {
            Inline::Link(Link {
                target: LinkTarget::External(url),
                ..
            }) => Some(url.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(targets, vec!["mailto:a@example.org", edge.as_str()]);
    let texts = paragraph
        .inlines
        .iter()
        .filter(|inline| matches!(inline, Inline::Run(_)))
        .count();
    assert_eq!(texts, 3, "the three refused links stay as their text");
}

/// `PROSE-IO-155`: the page a document holds leaves for Word as itself, and
/// the report names no page lost.
#[test]
fn the_page_of_the_document_leaves_as_itself() {
    let mut ir = representable();
    let page = PageSetup {
        width: PrintLength::<Pt>::new(612.0),
        height: PrintLength::<Pt>::new(792.0),
        margins: Margins {
            top: PrintLength::<Pt>::new(56.7),
            bottom: PrintLength::<Pt>::new(56.7),
            left: PrintLength::<Pt>::new(56.7),
            right: PrintLength::<Pt>::new(56.7),
        },
        orientation: Orientation::Portrait,
    };
    ir.meta.page = Some(page);
    let (back, report) = round_trip(&ir);
    assert_eq!(back.meta.page, Some(page));
    assert_eq!(
        report
            .count(
                ProseConstruct::Feature(UnsupportedFeature::PageFormat),
                Outcome::Approximated
            )
            .get(),
        0
    );
}

/// `PROSE-IO-174`: a drop cap leaves as a framed paragraph of the letter,
/// with its place, lines and distance. The paragraph of the rest follows. A quotation mark before the letter leaves with it.
#[test]
fn a_drop_cap_leaves_as_a_framed_letter() {
    use ambre_docx::model::{DropCap, DropCapLines, DropCapPosition, Placement};
    let cap = DropCap {
        position: DropCapPosition::Dropped,
        lines: Bounded::<DropCapLines>::of_u8::<2>(),
        font: Some(ambre_core::FontFamily::Other("Garamond".to_owned())),
        distance: PrintLength::<Pt>::new(4.5),
    };
    let ir = ProseIr {
        blocks: vec![IrBlock::Paragraph {
            style: None,
            tabs: Vec::new(),
            styled: OwnStyle::Plain,
            runs: vec![IrRun {
                bold: Some(ambre_core::Weight::Bold),
                ..IrRun::plain("\u{201C}Once upon a time")
            }],
            format: Default::default(),
            drop_cap: Some(cap.clone()),
        }],
        ..ProseIr::default()
    };
    let (document, _) = write(&ir, &Zone::utc());
    let bytes = ambre_docx::write(&document).expect("the model writes");
    let mut package = ambre_docx::opc::Package::open(bytes.as_bytes()).expect("the package opens");
    let name = ambre_docx::opc::PartName::new("word/document.xml").expect("a part name");
    let part = package
        .part(&name)
        .expect("the part reads")
        .expect("the part is there");
    let xml = String::from_utf8_lossy(part.as_bytes()).into_owned();
    assert!(
        xml.contains(
            "<w:framePr w:dropCap=\"drop\" w:lines=\"2\" w:hSpace=\"90\" \
             w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"text\"/>"
        ),
        "{xml}"
    );
    let read = ambre_docx::read(bytes.as_bytes())
        .expect("the package reads")
        .document;
    let [Block::Paragraph(letter), Block::Paragraph(rest)] = read.body.as_slice() else {
        panic!("two paragraphs: {:?}", read.body);
    };
    assert_eq!(letter.placement, Placement::Framed);
    assert_eq!(letter.drop_cap.as_ref(), Some(&cap));
    let Some(Inline::Run(run)) = letter.inlines.first() else {
        panic!("the letter is a run");
    };
    assert_eq!(run.text, "\u{201C}O");
    assert_eq!(run.format.font.as_deref(), Some("Garamond"));
    assert_eq!(run.format.bold, Some(ambre_core::Weight::Bold));
    assert_eq!(rest.placement, Placement::InFlow);
    assert_eq!(rest.drop_cap, None);
    let Some(Inline::Run(run)) = rest.inlines.first() else {
        panic!("the rest is a run");
    };
    assert_eq!(run.text, "nce upon a time");
}

/// A picture on the side `align` names, with text beside it.
fn beside(align: crate::IrImageAlign) -> crate::IrImage {
    crate::IrImage {
        alt: Validated::new("a cat"),
        align,
        wrap: crate::IrImageWrap::Beside(ambre_core::PrintLength::new(12.0)),
        width: ambre_core::PrintLength::new(90.0),
        height: ambre_core::PrintLength::new(60.0),
        bytes: Some(crate::IrImageBytes {
            format: ambre_docx::model::ImageFormat::Png,
            data: ambre_core::Payload::new(vec![0]),
        }),
        ..crate::IrImage::default()
    }
}

/// How often `report` says a picture lost the text beside it.
fn alone(report: &FormReport) -> u32 {
    let feature = ProseConstruct::Feature(UnsupportedFeature::TextBeside);
    report.count(feature, Outcome::Approximated).get()
}

/// `PROSE-IO-203`: a picture with text beside it comes back before the text
/// it stands beside, on its side, with its distance, and nothing is lost.
#[test]
fn a_picture_comes_back_before_the_text_beside_it() {
    for align in [crate::IrImageAlign::Block, crate::IrImageAlign::Right] {
        let ir = ProseIr {
            blocks: vec![
                para(vec![IrRun::plain("before")]),
                IrBlock::Image(Box::new(beside(align))),
                para(vec![IrRun::plain("the text beside")]),
                para(vec![IrRun::plain("after")]),
            ],
            ..ProseIr::default()
        };
        let (back, report) = round_trip(&ir);
        assert_eq!(back.blocks, ir.blocks, "{align:?}");
        assert_eq!(report.entries().len(), 0, "{report:?}");
    }
}

/// `PROSE-IO-205`: a picture whose frame cannot say what the document holds
/// stands alone in the file, and the report says so.
#[test]
fn a_picture_a_frame_cannot_hold_stands_alone() {
    let text = || Some(para(vec![IrRun::plain("text")]));
    let left = beside(crate::IrImageAlign::Left);
    let captioned = crate::IrImage {
        caption: Validated::new("under it"),
        ..left.clone()
    };
    let unknown = crate::IrImage {
        wrap: crate::IrImageWrap::Unknown,
        ..left.clone()
    };
    for (image, next) in [
        (left.clone(), None),
        (left, Some(IrBlock::HRule)),
        (captioned, text()),
        (unknown, text()),
    ] {
        let case = format!("{image:?} before {next:?}");
        let ir = ProseIr {
            blocks: [Some(IrBlock::Image(Box::new(image))), next]
                .into_iter()
                .flatten()
                .collect(),
            ..ProseIr::default()
        };
        let (back, report) = round_trip(&ir);
        assert_eq!(alone(&report), 1, "{case}");
        let Some(IrBlock::Image(image)) = back.blocks.first() else {
            panic!("the picture comes first: {case}");
        };
        assert_eq!(image.wrap, crate::IrImageWrap::Alone, "{case}");
    }
}
