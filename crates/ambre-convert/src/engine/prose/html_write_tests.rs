use ambre_core::{FontFamily, FontSize, LinkUrl, Rgba};
use ambre_prose_form::{
    FormConstruct, FormOutcome, IrFootnote, IrLook, IrMeta, IrTableCell, StoredLevel, TodoMark,
};
use proptest::prelude::*;

use super::*;
use crate::engine::html;
use crate::markup::{HtmlData, HtmlTree};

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

/// Every element name and attribute of the tree a browser builds from
/// `text`, each as `name` or `name@attribute=value`.
fn elements(text: &str) -> Vec<String> {
    let tree: HtmlTree = html::read(text);
    let mut out = Vec::new();
    let mut stack = vec![HtmlTree::DOCUMENT];
    while let Some(id) = stack.pop() {
        let Some(node) = tree.get(id) else { continue };
        if let HtmlData::Element { name, attrs } = &node.data {
            out.push(name.clone());
            out.extend(
                attrs
                    .iter()
                    .map(|a| format!("{name}@{}={}", a.name, a.value)),
            );
        }
        stack.extend(node.children.iter().copied());
    }
    out
}

/// Whether the tree of `text` holds nothing a browser runs or loads. It
/// holds no script, no handler and no frame. Its one address is a link
/// a reader follows, or an anchor inside the file.
fn inert(text: &str) -> Result<(), String> {
    for element in elements(text) {
        let bad = match element.split_once('@') {
            None => ["script", "iframe", "object", "embed", "link", "img", "base"]
                .contains(&element.as_str()),
            Some((tag, attr)) => {
                let (name, value) = attr.split_once('=').unwrap_or((attr, ""));
                name.starts_with("on")
                    || ["src", "srcset", "action", "formaction", "data"].contains(&name)
                    || (name == "href"
                        && !(tag == "a"
                            && (value.starts_with("https://")
                                || value.starts_with("http://")
                                || value.starts_with("mailto:")
                                || value.starts_with("#fn-"))))
                    || (name == "style" && value.contains("url("))
            }
        };
        if bad {
            return Err(element);
        }
    }
    Ok(())
}

/// `PROSE-IO-063`: the file names its stylesheet in its head and needs
/// no other file: no link, no address a browser loads.
#[test]
fn the_file_stands_alone_with_its_stylesheet_in_the_head() {
    let ir = ProseIr {
        blocks: vec![para(vec![IrRun::plain("hello")])],
        ..ProseIr::default()
    };
    let (text, report) = write(&ir);
    let head = text.split("</head>").next().unwrap_or_default();
    assert!(head.contains("<style>body{"), "{head}");
    assert!(head.contains("Content-Security-Policy"), "{head}");
    assert!(!text.contains("url("), "{text}");
    assert_eq!(inert(&text), Ok(()));
    assert!(report.entries().is_empty(), "{report:?}");
    assert!(elements(&text).contains(&"style".to_owned()));
}

/// `PROSE-IO-019`: the header and the footer have no element, so the
/// writer reports them, and the page format beside them.
#[test]
fn the_bands_and_the_page_are_reported() {
    let ir = ProseIr {
        meta: IrMeta {
            paged: Paging::Paged,
            bands: Banding::Banded,
            ..IrMeta::default()
        },
        ..ProseIr::default()
    };
    let (_, report) = write(&ir);
    for feature in [
        UnsupportedFeature::HeaderAndFooter,
        UnsupportedFeature::PageFormat,
    ] {
        assert_eq!(
            report
                .count(FormConstruct::Feature(feature), FormOutcome::Dropped)
                .get(),
            1,
            "{feature:?}"
        );
    }
}

/// A link a host may not open is written as its text alone, and every
/// text that looks like markup is escaped.
#[test]
fn a_hostile_text_and_link_are_written_inert() {
    let run = |text: &str, link: &str| IrRun {
        link: Some(LinkUrl::new(link.to_owned())),
        ..IrRun::plain(text)
    };
    let ir = ProseIr {
        meta: IrMeta {
            title: Some("</title><script>alert(1)</script>".to_owned()),
            ..IrMeta::default()
        },
        blocks: vec![
            para(vec![
                run("<script>alert(1)</script>", "javascript:alert(1)"),
                run(
                    "x\" onmouseover=\"alert(1)",
                    "https://example.com/\"onclick=\"a",
                ),
                run("data", "data:text/html,<script>alert(1)</script>"),
            ]),
            IrBlock::CodeBlock {
                lang: None,
                text: "</code></pre><img src=x onerror=alert(1)>".to_owned(),
            },
        ],
        ..ProseIr::default()
    };
    let (text, _) = write(&ir);
    assert_eq!(inert(&text), Ok(()), "{text}");
    assert!(!text.contains("javascript:"), "{text}");
    assert!(!text.contains("<script"), "{text}");
}

fn hostile_text() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "[<>\"'&=/ a-z:;()]{0,40}",
        Just("<script>alert(1)</script>".to_owned()),
        Just("\" onload=\"x".to_owned()),
        Just("javascript:alert(1)".to_owned()),
    ]
}

fn hostile_run() -> impl Strategy<Value = IrRun> {
    (
        hostile_text(),
        proptest::option::of(hostile_text()),
        proptest::option::of(hostile_text()),
        any::<u32>(),
        any::<bool>(),
    )
        .prop_map(|(text, link, family, bits, bold)| IrRun {
            link: link.map(LinkUrl::new),
            bold: bold.then_some(Weight::Bold),
            look: IrLook {
                color: Some(Rgba::from_bits(bits)),
                background: None,
                font_size: FontSize::new(12.0),
                font_family: family.map(|f| FontFamily::from_label(&f)),
            },
            ..IrRun::plain(text)
        })
}

proptest! {
    /// `PROSE-IO-064`: the file holds no script, no handler and no
    /// address a browser loads. That holds for any text, link, family,
    /// title or code the document holds.
    #[test]
    fn the_file_is_inert_whatever_the_document_holds(
        runs in proptest::collection::vec(hostile_run(), 0..6),
        title in proptest::option::of(hostile_text()),
        code in hostile_text(),
        note in hostile_run(),
    ) {
        let ir = ProseIr {
            meta: IrMeta { title, ..IrMeta::default() },
            blocks: vec![
                para(runs.clone()),
                IrBlock::ListItem {
                    style: IrListStyle::Todo(TodoMark::Done),
                    runs,
                    children: Vec::new(),
                    format: Default::default(),
                    marker: Default::default(),
                    paragraph_style: None,
                },
                IrBlock::CodeBlock { lang: None, text: code },
            ],
            footnotes: vec![IrFootnote {
                ordinal: ambre_core::Ordinal::FIRST,
                runs: vec![note],
                format: ambre_docx::model::ParagraphFormat::default(),
            }],
            ..ProseIr::default()
        };
        let (text, _) = write(&ir);
        prop_assert_eq!(inert(&text), Ok(()));
    }
}

/// A form the writer writes reads back through the import walk as the
/// same form: the blocks, the nesting, the marks and the look.
#[test]
fn a_written_form_reads_back_as_itself() {
    let marked = IrRun {
        bold: Some(Weight::Bold),
        italic: Some(Slant::Italic),
        underline: Some(Underline::Underlined),
        strikethrough: Some(Strikethrough::Struck),
        link: Some(LinkUrl::new("https://example.com/?a=1&b=2".to_owned())),
        look: IrLook {
            color: Some(Rgba::from_bits(0xff00_00ff)),
            background: Some(Rgba::from_bits(0xffff_00ff)),
            font_size: FontSize::new(13.5),
            font_family: Some(FontFamily::from_label("Georgia")),
        },
        ..IrRun::plain("rich")
    };
    let item = |style, text: &str, children| IrBlock::ListItem {
        style,
        runs: vec![IrRun::plain(text)],
        children,
        format: Default::default(),
        marker: Default::default(),
        paragraph_style: None,
    };
    let ir = ProseIr {
        blocks: vec![
            IrBlock::Heading {
                style: None,
                level: StoredLevel::from_stored(2),
                runs: vec![IrRun::plain("Title")],
                format: Default::default(),
            },
            para(vec![
                IrRun::plain("plain "),
                marked,
                IrRun {
                    superscript: Superscript::Raised,
                    ..IrRun::plain("2")
                },
            ]),
            item(
                IrListStyle::Bullet,
                "one",
                vec![item(
                    IrListStyle::Ordered(IrOrderedStyle::LowerRoman),
                    "two",
                    Vec::new(),
                )],
            ),
            item(IrListStyle::Todo(TodoMark::Done), "done", Vec::new()),
            IrBlock::CodeBlock {
                lang: ambre_core::Validated::parse("rust".to_owned()).ok(),
                text: "fn a() {}\n    b();".to_owned(),
            },
        ],
        ..ProseIr::default()
    };
    let (text, report) = write(&ir);
    assert!(report.entries().is_empty(), "{report:?}");
    let (back, _) =
        super::super::html_doc::read(super::super::html_read::read_document(&html::read(&text)));
    assert_eq!(back.blocks, ir.blocks, "{text}");
}

/// `PROSE-IO-186`: a filled cell leaves HTML with its fill as the ground of
/// the cell, and the report names no loss.
#[test]
fn a_filled_cell_leaves_html_with_its_fill() {
    let cell = |fill| IrTableCell {
        styled: OwnStyle::Plain,
        fill,
        border: None,
        blocks: vec![para(vec![IrRun::plain("x")])],
    };
    let ir = ProseIr {
        blocks: vec![IrBlock::Table {
            columns: Vec::new(),
            rules: ambre_prose_form::TableRules::Drawn,
            place: ambre_prose_form::TablePlace::Left,
            merged: Merging::Unmerged,
            rows: vec![IrTableRow {
                role: ambre_prose_form::RowRole::Body,
                min_height: None,
                cant_split: ambre_prose_form::RowSplit::Splits,
                cells: vec![
                    cell(Some(ambre_core::Rgb::from_bits(0x00ff_cc99))),
                    cell(None),
                ],
            }],
        }],
        ..ProseIr::default()
    };
    let (text, report) = write(&ir);
    let tds: Vec<String> = elements(&text)
        .into_iter()
        .filter(|e| e.starts_with("td"))
        .collect();
    assert!(
        tds.contains(&"td@style=background-color:#ffcc99".to_owned()),
        "{tds:?}"
    );
    assert_eq!(
        report
            .count(
                FormConstruct::Feature(UnsupportedFeature::CellFormatting),
                FormOutcome::Dropped
            )
            .get(),
        0
    );
}

/// `PROSE-STYLE-082`: HTML has no named style, so the style a list item
/// names is reported as dropped.
#[test]
fn the_style_a_list_item_names_is_reported_as_dropped() {
    let ir = ProseIr {
        blocks: vec![IrBlock::ListItem {
            style: IrListStyle::Bullet,
            runs: vec![IrRun::plain("step")],
            children: Vec::new(),
            format: Default::default(),
            marker: Default::default(),
            paragraph_style: Some(ambre_core::Redacted::new("Steps".to_owned())),
        }],
        ..ProseIr::default()
    };
    let (text, report) = write(&ir);
    assert!(text.contains("<li>step</li>"), "{text}");
    assert_eq!(
        report
            .count(
                FormConstruct::Feature(UnsupportedFeature::ParagraphFormatting),
                FormOutcome::Dropped
            )
            .get(),
        1
    );
}
