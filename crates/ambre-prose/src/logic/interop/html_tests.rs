use super::*;
use crate::message::{DropCap, DropCapLines, DropCapPosition};
use ambre_prose_form::{IrBlock, IrRun, OwnStyle};

/// `PROSE-IO-184`: the letter of a drop cap leaves in a span floated left,
/// as high as the lines it spans, at its distance from the text, in its
/// family. The rest of the text follows it in the same paragraph.
#[test]
fn a_drop_cap_leaves_as_a_floated_letter() {
    let ir = ProseIr {
        blocks: vec![IrBlock::Paragraph {
            style: None,
            styled: OwnStyle::Plain,
            runs: vec![IrRun::plain("Once upon a time")],
            tabs: Vec::new(),
            format: Default::default(),
            drop_cap: Some(DropCap {
                position: DropCapPosition::Dropped,
                lines: ambre_core::Bounded::<DropCapLines>::of_u8::<3>(),
                font: Some(ambre_core::FontFamily::Other("Garamond".to_owned())),
                distance: ambre_core::PrintLength::<ambre_core::Pt>::new(4.0),
            }),
        }],
        ..ProseIr::default()
    };
    let (file, report) = write(&ir, &crate::logic::conversion::host_converter()).expect("writes");
    let html = String::from_utf8_lossy(file.as_bytes()).into_owned();
    assert!(
        html.contains(
            "<p><span style=\"float:left;font-size:calc(3 * 1.2em);line-height:1;\
             margin-right:4pt;font-family:&#39;Garamond&#39;\">O</span>nce upon a time</p>"
        ),
        "{html}"
    );
    assert!(report.entries().is_empty(), "{report:?}");
}
