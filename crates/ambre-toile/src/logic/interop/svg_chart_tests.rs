use super::*;
use crate::logic::interop::ExportElement;
use crate::message::ElementKind;
use ambre_core::Px;
use kurbo::{Line, Rect};

fn drawn(ops: Vec<DrawOp>) -> String {
    let el = ExportElement::new(ElementKind::Chart, Rect::new(100.0, 50.0, 300.0, 150.0));
    let drawing = ChartDrawing {
        ops,
        size: Size::new(400.0, 200.0),
        weights: Vec::new(),
    };
    chart_shapes(&el, &drawing, "chart-7")
}

/// `TOILE-IO-226`. Each call lands in world units under the transforms above
/// it, and a clip holds the shapes between its two calls alone.
#[test]
fn a_drawing_lands_in_the_box_of_its_chart() {
    let ink = Rgba::from_bits(0x1122_33FF);
    let svg = drawn(vec![
        DrawOp::PushTransform(Affine::scale(2.0)),
        DrawOp::PushClip(Rect::new(0.0, 0.0, 100.0, 100.0)),
        DrawOp::FillRect {
            rect: Rect::new(10.0, 20.0, 30.0, 40.0),
            color: ink,
        },
        DrawOp::PopClip,
        DrawOp::PopTransform,
        DrawOp::StrokeLine {
            line: Line::new((0.0, 0.0), (400.0, 200.0)),
            color: ink,
            width: Px::new(2.0),
        },
    ]);
    assert_eq!(
        svg,
        "<clipPath id=\"chart-7-1\"><rect x=\"100\" y=\"50\" width=\"100\" height=\"100\"/>\
         </clipPath><g clip-path=\"url(#chart-7-1)\"><rect x=\"110\" y=\"70\" width=\"20\" \
         height=\"20\" fill=\"#112233\"/></g><line x1=\"100\" y1=\"50\" x2=\"300\" y2=\"150\" \
         fill=\"none\" stroke=\"#112233\" stroke-width=\"1\" stroke-linejoin=\"round\"/>"
    );
}

/// `TOILE-289`: the debug form of a drawing prints no text of the chart.
#[test]
fn the_debug_form_of_a_drawing_prints_no_text() {
    let drawing = ChartDrawing {
        ops: vec![DrawOp::PopClip],
        size: Size::new(4.0, 2.0),
        weights: Vec::new(),
    };
    assert_eq!(
        format!("{drawing:?}"),
        "ChartDrawing { ops: 1, size: 4.0W\u{d7}2.0H, .. }"
    );
}
