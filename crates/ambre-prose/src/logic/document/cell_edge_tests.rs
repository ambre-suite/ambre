use ambre_core::{BorderLine, PrintLength, Pt, Rgb};

use super::{encode, parse};
use crate::message::CellEdge;

fn edge(width: f32, line: BorderLine, colour: u32) -> CellEdge {
    CellEdge {
        width: PrintLength::<Pt>::new(width),
        line,
        colour: Rgb::from_bits(colour),
    }
}

/// An edge reads back whole: its width, its line and its colour.
#[test]
fn an_edge_reads_back_its_width_its_line_and_its_colour() {
    for line in [
        BorderLine::Solid,
        BorderLine::Dashed,
        BorderLine::Dotted,
        BorderLine::Medium,
        BorderLine::Thick,
        BorderLine::Double,
    ] {
        let written = edge(1.5, line, 0x1f_4e79);
        assert_eq!(parse(&encode(Some(written))), Some(written));
    }
    assert_eq!(
        encode(Some(edge(0.5, BorderLine::Dashed, 0x1f_4e79))),
        "0.5 dashed #1f4e79"
    );
}

/// No edge stores a width of zero, and reads back as no edge.
#[test]
fn no_edge_reads_back_as_none() {
    assert_eq!(parse(&encode(None)), None);
    assert_eq!(parse("-1 solid #000000"), None);
    assert_eq!(parse("NaN solid #000000"), None);
    assert_eq!(parse(""), None);
}

/// A line Prose does not draw reads as a solid line of its width.
#[test]
fn a_line_prose_does_not_draw_reads_as_solid() {
    assert_eq!(
        parse("2 wave #ff0000"),
        Some(edge(2.0, BorderLine::Solid, 0xff_0000))
    );
}
