use ambre_prose_form::{FormConstruct as ProseConstruct, MarkdownFlavor};

use super::*;
use crate::engine::prose::md_write;

/// [`read`] over a file of `bytes`, which a test writes as text.
fn read_bytes(bytes: &[u8]) -> Result<(ProseIr, FormReport), std::str::Utf8Error> {
    std::str::from_utf8(bytes).map(read)
}

fn blocks(markdown: &str) -> Vec<IrBlock> {
    read_bytes(markdown.as_bytes()).expect("reads").0.blocks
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

#[test]
fn blocks_and_marks_read_into_the_form() {
    let read = blocks(
        "# Title\n\nSome **bold** and [a link](https://x.org).\n\n```rust\nlet a = 1;\n```\n",
    );
    assert_eq!(
        read,
        vec![
            IrBlock::Heading {
                style: None,
                level: StoredLevel::of(HeadingLevel::H1),
                runs: vec![IrRun::plain("Title")],
                format: Default::default(),
            },
            para(vec![
                IrRun::plain("Some "),
                IrRun {
                    bold: Some(Weight::Bold),
                    ..IrRun::plain("bold")
                },
                IrRun::plain(" and "),
                IrRun {
                    link: Some("https://x.org".into()),
                    ..IrRun::plain("a link")
                },
                IrRun::plain("."),
            ]),
            IrBlock::CodeBlock {
                lang: Validated::<CodeLang>::parse("rust").ok(),
                text: "let a = 1;".to_owned()
            },
        ]
    );
}

#[test]
fn a_nested_list_nests_and_a_task_is_a_todo() {
    let read = blocks("1. one\n   - inner\n2. two\n\n- [x] done\n");
    let item = |style, text: &str, children| IrBlock::ListItem {
        style,
        runs: vec![IrRun::plain(text)],
        children,
        format: Default::default(),
        marker: Default::default(),
        paragraph_style: None,
    };
    let decimal = IrListStyle::Ordered(IrOrderedStyle::Decimal);
    assert_eq!(
        read,
        vec![
            item(
                decimal,
                "one",
                vec![item(IrListStyle::Bullet, "inner", Vec::new())]
            ),
            item(decimal, "two", Vec::new()),
            item(IrListStyle::Todo(TodoMark::Done), "done", Vec::new()),
        ]
    );
}

#[test]
fn a_pipe_table_reads_as_rows_of_cells() {
    let read = blocks("| a | b |\n|---|---|\n| 1 | 2 |\n");
    let IrBlock::Table { rows, .. } = &read[0] else {
        panic!("{read:?}");
    };
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].cells[1].blocks, vec![para(vec![IrRun::plain("2")])]);
}

/// `PROSE-IO-005`: what the form has no place for is named, and the
/// quote's text is kept.
#[test]
fn an_unknown_element_is_reported_and_its_text_kept() {
    let (ir, report) = read_bytes(b"> quoted\n\n<div>raw</div>\n\n![alt](x.png)\n").expect("reads");
    assert_eq!(ir.blocks, vec![para(vec![IrRun::plain("quoted")])]);
    let dropped: Vec<_> = report
        .entries()
        .iter()
        .filter_map(|entry| match entry.construct {
            ProseConstruct::Element(element) => Some(element.label()),
            _ => None,
        })
        .collect();
    assert_eq!(dropped, ["block quote", "HTML", "image"]);
}

/// A list nested past the cap lands at the cap, and says so.
#[test]
fn a_hostile_nesting_is_capped() {
    let mut markdown = String::new();
    for depth in 0..200 {
        markdown.push_str(&"  ".repeat(depth));
        markdown.push_str("- x\n");
    }
    let (ir, report) = read_bytes(markdown.as_bytes()).expect("reads");
    fn depth(blocks: &[IrBlock]) -> usize {
        blocks
            .iter()
            .map(|b| match b {
                IrBlock::ListItem { children, .. } => 1 + depth(children),
                _ => 0,
            })
            .max()
            .unwrap_or(0)
    }
    assert!(
        Count::<ListDepth>::of(depth(&ir.blocks)) <= MAX_LIST_DEPTH,
        "{}",
        depth(&ir.blocks)
    );
    assert!(!report.entries().is_empty());
}

/// Written then read, the form comes back: the reader and the writer
/// agree on every construct both carry.
#[test]
fn what_the_writer_writes_the_reader_reads_back() {
    let source = "## Plan\n\nA *b* **c** ~~d~~ `e` [f](https://g.org)\n\n1. one\n   - two\n\n- [ ] three\n\n| h | i |\n| --- | --- |\n| j | k |\n\n```\ncode\n```\n\n---\n";
    let (ir, _) = read_bytes(source.as_bytes()).expect("reads");
    let (written, _) = md_write::write(&ir, MarkdownFlavor::Gfm);
    assert_eq!(written, source);
}
