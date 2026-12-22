use ambre_prose_form::{
    CodeLang, FootnoteCall, FormConstruct, FormOutcome, FormReport, HeadingLevel, IrFootnote,
    IrMeta, IrTableCell, IrThread, StoredLevel, TodoMark,
};

use super::*;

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

fn ir(blocks: Vec<IrBlock>) -> ProseIr {
    ProseIr {
        blocks,
        ..ProseIr::default()
    }
}

/// `PROSE-IO-067`: a target that could run code is exported as its text
/// alone, and a web or mail target as a link.
#[test]
fn a_link_that_could_run_code_exports_as_its_text() {
    let link = |url: &str, text: &str| IrRun {
        link: Some(url.into()),
        ..IrRun::plain(text)
    };
    let doc = ir(vec![para(vec![
        link("javascript:alert(1)", "run"),
        IrRun::plain(" "),
        link(" data:text/html,x", "data"),
        IrRun::plain(" "),
        link("mailto:a@example.org", "mail"),
    ])]);
    let (text, _) = write(&doc, MarkdownFlavor::Gfm);
    assert_eq!(text, "run data [mail](mailto:a@example.org)\n");
}

/// `PROSE-IO-069`: a target longer than a copy writes is exported as its
/// text alone, and one at the cap as a link.
#[test]
fn a_link_longer_than_a_copy_writes_exports_as_its_text() {
    let base = "https://example.org/";
    let max = ambre_prose_form::link::HREF_MAX.saturating_len().to_usize();
    let edge = format!("{base}{}", "a".repeat(max - base.len()));
    let long = format!("{edge}a");
    let link = |url: &str, text: &str| IrRun {
        link: Some(url.into()),
        ..IrRun::plain(text)
    };
    let doc = ir(vec![para(vec![
        link(&long, "long"),
        IrRun::plain(" "),
        link(&edge, "edge"),
    ])]);
    let (text, _) = write(&doc, MarkdownFlavor::Gfm);
    assert_eq!(text, format!("long [edge]({edge})\n"));
}

/// `PROSE-IO-068`: a target the gate lets through still cannot end the
/// destination, the paragraph or the block it sits in.
#[test]
fn a_link_target_cannot_break_out_of_its_destination() {
    let cases = [
        (
            "https://a\n\n[x](javascript:alert(1))",
            "[t](<https://a%0A%0A[x](javascript:alert(1))>)\n",
        ),
        ("https://a\n\n# H", "[t](https://a%0A%0A#%20H)\n"),
        ("https://a/)b", "[t](<https://a/)b>)\n"),
        ("https://a/<b>", "[t](https://a/%3Cb%3E)\n"),
        ("https://a/\\", "[t](https://a/%5C)\n"),
        ("https://a/\u{7f}\tb", "[t](https://a/%7F%09b)\n"),
    ];
    for (url, expected) in cases {
        let doc = ir(vec![para(vec![IrRun {
            link: Some(url.into()),
            ..IrRun::plain("t")
        }])]);
        let (text, _) = write(&doc, MarkdownFlavor::Gfm);
        assert_eq!(text, expected, "{url:?}");
    }
}

fn features(report: &FormReport) -> Vec<&'static str> {
    report
        .entries()
        .iter()
        .filter_map(|entry| match entry.construct {
            FormConstruct::Feature(feature) => Some(feature.label()),
            _ => None,
        })
        .collect()
}

fn cell(text: &str) -> IrTableCell {
    IrTableCell {
        border: None,
        fill: None,
        styled: OwnStyle::Plain,
        blocks: vec![para(vec![IrRun::plain(text)])],
    }
}

fn table() -> IrBlock {
    IrBlock::Table {
        columns: Vec::new(),
        rules: ambre_prose_form::TableRules::Drawn,
        place: ambre_prose_form::TablePlace::Left,
        merged: Merging::Unmerged,
        rows: vec![
            IrTableRow {
                role: ambre_prose_form::RowRole::Body,
                min_height: None,
                cant_split: ambre_prose_form::RowSplit::Splits,
                cells: vec![cell("a"), cell("b")],
            },
            IrTableRow {
                role: ambre_prose_form::RowRole::Body,
                min_height: None,
                cant_split: ambre_prose_form::RowSplit::Splits,
                cells: vec![cell("1"), cell("2")],
            },
        ],
    }
}

#[test]
fn blocks_and_marks_write_as_markdown() {
    let bold = IrRun {
        bold: Some(Weight::Bold),
        ..IrRun::plain("bold")
    };
    let both = IrRun {
        bold: Some(Weight::Bold),
        italic: Slant::Italic,
        ..IrRun::plain("both")
    };
    let link = IrRun {
        link: Some("https://example.org".into()),
        ..IrRun::plain("here")
    };
    let doc = ir(vec![
        IrBlock::Heading {
            style: None,
            level: StoredLevel::of(HeadingLevel::H2),
            runs: vec![IrRun::plain("Title")],
            format: Default::default(),
        },
        para(vec![bold, both, IrRun::plain(" and "), link]),
        IrBlock::CodeBlock {
            lang: Validated::<CodeLang>::parse("rust").ok(),
            text: "fn main() {}".to_owned(),
        },
    ]);
    let (text, report) = write(&doc, MarkdownFlavor::Gfm);
    assert_eq!(
        text,
        "## Title\n\n**bold*both*** and [here](https://example.org)\n\n```rust\nfn main() {}\n```\n"
    );
    assert!(report.entries().is_empty(), "{report:?}");
}

#[test]
fn nested_lists_indent_under_their_marker() {
    let item = |style, text: &str, children| IrBlock::ListItem {
        style,
        runs: vec![IrRun::plain(text)],
        children,
        format: Default::default(),
        marker: Default::default(),
        paragraph_style: None,
    };
    let doc = ir(vec![
        item(
            IrListStyle::Ordered(IrOrderedStyle::Decimal),
            "one",
            vec![item(IrListStyle::Bullet, "inner", Vec::new())],
        ),
        item(
            IrListStyle::Ordered(IrOrderedStyle::Decimal),
            "two",
            Vec::new(),
        ),
        item(IrListStyle::Todo(TodoMark::Done), "done", Vec::new()),
    ]);
    let (text, _) = write(&doc, MarkdownFlavor::Gfm);
    assert_eq!(text, "1. one\n   - inner\n2. two\n\n- [x] done\n");
}

/// `PROSE-FEAT-091`: the form carries the stored level; the writer spells
/// the nearest one Markdown has and says so.
#[test]
fn a_level_beyond_six_is_spelled_six_and_reported() {
    let doc = ir(vec![IrBlock::Heading {
        style: None,
        level: StoredLevel::from_stored(9),
        runs: vec![IrRun::plain("deep")],
        format: Default::default(),
    }]);
    let (text, report) = write(&doc, MarkdownFlavor::Gfm);
    assert_eq!(text, "###### deep\n");
    assert_eq!(features(&report), ["heading level outside 1 to 6"]);
}

/// `PROSE-IO-061`: CommonMark has no table, to-do or footnote, so none is
/// written, and each is reported.
#[test]
fn commonmark_writes_no_table_todo_or_footnote() {
    let mut doc = ir(vec![
        table(),
        IrBlock::ListItem {
            style: IrListStyle::Todo(TodoMark::Open),
            runs: vec![IrRun::plain("task")],
            children: Vec::new(),
            format: Default::default(),
            marker: Default::default(),
            paragraph_style: None,
        },
        para(vec![IrRun {
            footnote_ref: Some(Ordinal::<FootnoteCall>::FIRST),
            ..IrRun::plain("claim")
        }]),
    ]);
    doc.footnotes.push(IrFootnote {
        ordinal: Ordinal::<FootnoteCall>::FIRST,
        runs: vec![IrRun::plain("source")],
        format: ambre_docx::model::ParagraphFormat::default(),
    });
    let (text, report) = write(&doc, MarkdownFlavor::CommonMark);
    assert!(!text.contains('|'), "{text}");
    assert!(!text.contains("[ ]"), "{text}");
    assert!(!text.contains("[^"), "{text}");
    assert!(!text.contains("source"), "{text}");
    assert_eq!(features(&report), ["table", "to-do item", "footnote"]);
    let (gfm, _) = write(&doc, MarkdownFlavor::Gfm);
    assert!(gfm.contains("| a | b |\n| --- | --- |\n| 1 | 2 |"), "{gfm}");
    assert!(gfm.contains("- [ ] task"), "{gfm}");
    assert!(
        gfm.contains("claim[^1]") && gfm.contains("[^1]: source"),
        "{gfm}"
    );
}

/// `PROSE-IO-018`: the page model and every mark Markdown lacks are named.
#[test]
fn what_markdown_lacks_is_reported_once_each() {
    let mut doc = ir(vec![
        para(vec![
            IrRun {
                underline: ambre_core::Underline::Underlined,
                ..IrRun::plain("u")
            },
            IrRun {
                underline: ambre_core::Underline::Underlined,
                styled: OwnStyle::Styled,
                comments: vec![ambre_core::index::Pos::<IrThread>::ZERO],
                ..IrRun::plain("v")
            },
        ]),
        IrBlock::PageBreak,
        IrBlock::Toc,
    ]);
    doc.meta = IrMeta {
        title: None,
        paged: Paging::Paged,
        bands: Banding::Banded,
        page: None,
        header: None,
        footer: None,
    };
    let (_, report) = write(&doc, MarkdownFlavor::Gfm);
    assert_eq!(
        features(&report),
        [
            "page format",
            "header and footer",
            UnsupportedFeature::Underline.label(),
            UnsupportedFeature::Styling.label(),
            UnsupportedFeature::Comment.label(),
            "page break",
            "table of contents"
        ]
    );
    assert!(matches!(
        report.entries().get(2),
        Some(entry) if matches!(entry.construct, FormConstruct::Feature(_))
            && entry.count.get() == 2
    ));
}

#[test]
fn syntax_in_text_is_escaped() {
    let doc = ir(vec![
        para(vec![IrRun::plain("# not a heading *nor* [a link]")]),
        para(vec![IrRun::plain("1. not a list")]),
        para(vec![IrRun {
            code: InlineCode::Code,
            ..IrRun::plain("a`b")
        }]),
    ]);
    let (text, _) = write(&doc, MarkdownFlavor::Gfm);
    assert_eq!(
        text,
        "\\# not a heading \\*nor\\* \\[a link\\]\n\n\\1. not a list\n\n``a`b``\n"
    );
}

/// `PROSE-IO-186`: Markdown has no fill, so a filled cell is reported as
/// dropped cell formatting.
#[test]
fn a_filled_cell_is_reported_in_markdown() {
    let mut block = table();
    if let IrBlock::Table { rows, .. } = &mut block
        && let Some(first) = rows.first_mut().and_then(|row| row.cells.first_mut())
    {
        first.fill = Some(ambre_core::Rgb::from_bits(0x00ff_cc99));
    }
    let ir = ProseIr {
        blocks: vec![block],
        ..ProseIr::default()
    };
    let (_, report) = write(&ir, MarkdownFlavor::Gfm);
    assert_eq!(
        report
            .count(
                FormConstruct::Feature(UnsupportedFeature::CellFormatting),
                FormOutcome::Dropped
            )
            .get(),
        1
    );
}

/// `PROSE-STYLE-082`: Markdown has no named style, so the style a list item
/// names is reported as dropped, nested items included.
#[test]
fn the_style_a_list_item_names_is_reported_as_dropped() {
    let item = |children| IrBlock::ListItem {
        style: IrListStyle::Bullet,
        runs: vec![IrRun::plain("step")],
        children,
        format: Default::default(),
        marker: Default::default(),
        paragraph_style: Some(ambre_core::Redacted::new("Steps".to_owned())),
    };
    let (text, report) = write(&ir(vec![item(vec![item(Vec::new())])]), MarkdownFlavor::Gfm);
    assert!(text.contains("step"), "{text}");
    assert_eq!(
        report
            .count(
                FormConstruct::Feature(UnsupportedFeature::ParagraphFormatting),
                FormOutcome::Dropped
            )
            .get(),
        2
    );
}
