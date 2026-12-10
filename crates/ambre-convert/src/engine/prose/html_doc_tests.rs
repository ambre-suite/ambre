use ambre_prose_form::{FormConstruct, FormOutcome, HeadingLevel, TodoMark};

use super::*;

fn read_html(html: &str) -> (ProseIr, FormReport) {
    read(super::super::html_read::read_document(
        &crate::engine::html::read(html),
    ))
}

fn dropped(report: &FormReport, element: DroppedElement) -> u32 {
    report
        .count(FormConstruct::Element(element), FormOutcome::Dropped)
        .get()
}

fn text_of(ir: &ProseIr) -> String {
    fn walk(blocks: &[IrBlock], out: &mut String) {
        for block in blocks {
            match block {
                IrBlock::Paragraph { runs, .. } | IrBlock::Heading { runs, .. } => {
                    out.extend(runs.iter().map(|r| r.text.as_str()));
                }
                IrBlock::ListItem { runs, children, .. } => {
                    out.extend(runs.iter().map(|r| r.text.as_str()));
                    walk(children, out);
                }
                IrBlock::CodeBlock { text, .. } => out.push_str(text),
                _ => {}
            }
            out.push('|');
        }
    }
    let mut out = String::new();
    walk(&ir.blocks, &mut out);
    out
}

/// `PROSE-IO-016`, `PROSE-IO-062`: a script, a handler, a stylesheet, a
/// font and a frame reach no block, and the report names each kind. The
/// text around them lands.
#[test]
fn a_script_a_stylesheet_and_a_frame_are_named_and_never_kept() {
    let (ir, report) = read_html(concat!(
        "<html><head>",
        "<link rel=\"stylesheet\" href=\"https://tracker.example/a.css\">",
        "<link rel=\"preload\" as=\"font\" href=\"https://tracker.example/f.woff2\">",
        "<style>@import url(https://tracker.example/b.css);",
        "@font-face{src:url(https://tracker.example/c.woff)}</style>",
        "<script>fetch('https://tracker.example/')</script></head>",
        "<body onload=\"steal()\"><p onclick=\"steal()\">kept</p>",
        "<script>document.write('injected')</script>",
        "<iframe src=\"https://tracker.example/frame\">fallback</iframe>",
        "<object data=\"https://tracker.example/o\"></object>",
        "<p>also kept</p></body></html>"
    ));
    assert_eq!(text_of(&ir), "kept|also kept|");
    assert_eq!(dropped(&report, DroppedElement::Script), 4);
    assert_eq!(dropped(&report, DroppedElement::Stylesheet), 3);
    assert_eq!(dropped(&report, DroppedElement::EmbeddedContent), 2);
}

/// `PROSE-IO-023`, `PROSE-IO-054`: a picture that names an address is
/// reported unresolved, one carried in the file as data is reported
/// dropped, and neither lands. The reader has no way to fetch either:
/// the module declares no network crate.
#[test]
fn a_remote_picture_is_reported_unresolved() {
    let (ir, report) = read_html(concat!(
        "<p>a<img src=\"https://tracker.example/pixel.gif\" alt=\"x\">b</p>",
        "<img src=\"/relative.png\"><img src=\"data:image/png;base64,AAAA\">"
    ));
    assert_eq!(text_of(&ir), "ab|");
    assert_eq!(dropped(&report, DroppedElement::UnresolvedImage), 2);
    assert_eq!(dropped(&report, DroppedElement::Image), 1);
}

/// `PROSE-IO-005`, `PROSE-IO-098`: an element the walk does not
/// recognise is named, and its text kept. A table reads as one paragraph
/// per cell, approximated. A form control and a rule are named dropped.
#[test]
fn an_unknown_element_is_reported_and_its_text_kept() {
    let (ir, report) = read_html(concat!(
        "<p><blink>odd</blink> text</p><table><tr><td>a</td><td>b</td></tr></table>",
        "<hr><button>press</button><textarea>typed</textarea>"
    ));
    assert_eq!(text_of(&ir), "odd text|a|b|");
    assert_eq!(dropped(&report, DroppedElement::Html), 1);
    assert_eq!(dropped(&report, DroppedElement::FormControl), 2);
    assert_eq!(
        report
            .count(
                FormConstruct::Feature(ambre_prose_form::UnsupportedFeature::HorizontalRule),
                FormOutcome::Dropped
            )
            .get(),
        1
    );
    assert_eq!(
        report
            .count(
                FormConstruct::Feature(ambre_prose_form::UnsupportedFeature::Table),
                FormOutcome::Approximated
            )
            .get(),
        1
    );
}

/// A list inside an item nests under it, and a to-do item keeps its
/// mark.
#[test]
fn a_nested_list_nests_under_its_item() {
    let (ir, _) = read_html(concat!(
        "<h2>T</h2><ul><li>one<ol><li>two</li></ol></li>",
        "<li><input type=\"checkbox\" checked> done</li></ul>"
    ));
    let [
        IrBlock::Heading { level, .. },
        IrBlock::ListItem {
            style: IrListStyle::Bullet,
            children,
            ..
        },
        IrBlock::ListItem { style: todo, .. },
    ] = ir.blocks.as_slice()
    else {
        panic!("{:?}", ir.blocks);
    };
    assert_eq!(level.clamped(), HeadingLevel::H2);
    assert!(matches!(
        children.as_slice(),
        [IrBlock::ListItem {
            style: IrListStyle::Ordered(IrOrderedStyle::Decimal),
            ..
        }]
    ));
    assert_eq!(*todo, IrListStyle::Todo(TodoMark::Done));
}
