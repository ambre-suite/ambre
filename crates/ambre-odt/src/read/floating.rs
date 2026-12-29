//! How a frame of OpenDocument lets the text run around it.

use ambre_core::{PrintLength, Pt};
use ambre_docx::floating::{Across, Down, Frame, Wrap};
use ambre_docx::model::Alignment;

use crate::read::points;
use crate::xml::{Element, Ns};

/// What the text follows around a frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Contour {
    Box,
    Outline,
}

/// What the sides a frame names are the sides of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SidesOf {
    Text,
    Page,
}

/// What one graphic style declares of it. A property it leaves out is its
/// parent's.
#[derive(Clone, Copy, Default)]
pub(super) struct Floating {
    wrap: Option<Wrap>,
    contour: Option<Contour>,
    /// Whether the frame stands at the top of its paragraph.
    down: Option<Down>,
    sides: Option<SidesOf>,
    left: Option<PrintLength<Pt>>,
    right: Option<PrintLength<Pt>>,
}

impl Floating {
    pub(super) fn read(properties: &Element) -> Self {
        let style = |name: &str| properties.attr(Ns::Style, name);
        let margin = |name: &str| {
            properties
                .attr(Ns::Fo, name)
                .or_else(|| properties.attr(Ns::Fo, "margin"))
                .and_then(points)
        };
        let from_paragraph = !matches!(
            style("vertical-rel"),
            Some("page" | "page-content" | "frame" | "frame-content")
        );
        Self {
            wrap: style("wrap").map(|wrap| match wrap {
                "none" | "run-through" => Wrap::Apart,
                _ => Wrap::Box,
            }),
            contour: style("wrap-contour").map(|value| match value {
                "true" => Contour::Outline,
                _ => Contour::Box,
            }),
            down: style("vertical-pos").map(|place| match place {
                "top" | "from-top" if from_paragraph => Down::Top,
                _ => Down::Elsewhere,
            }),
            sides: style("horizontal-rel").map(|rel| match rel {
                "page" | "page-start-margin" | "page-end-margin" | "frame" => SidesOf::Page,
                _ => SidesOf::Text,
            }),
            left: margin("margin-left"),
            right: margin("margin-right"),
        }
    }
}

/// The frame `element` of a style and its parents, on the side `place`, over
/// a text `column` wide.
pub(super) fn frame<'a>(
    element: &Element,
    styles: impl Iterator<Item = &'a Floating> + Clone,
    place: Option<Alignment>,
    column: Option<PrintLength<Pt>>,
) -> Frame {
    let length = |name: &str| element.attr(Ns::Svg, name).and_then(points);
    let outline = styles.clone().find_map(|style| style.contour) == Some(Contour::Outline);
    let wrap = match styles.clone().find_map(|style| style.wrap) {
        Some(Wrap::Box) if outline => Wrap::Outline,
        Some(wrap) => wrap,
        None => Wrap::Apart,
    };
    let of_page = matches!(
        element.attr(Ns::Text, "anchor-type"),
        Some("page" | "frame")
    );
    let down = match styles.clone().find_map(|style| style.down) {
        _ if of_page => Down::Elsewhere,
        Some(Down::Elsewhere) => Down::Elsewhere,
        Some(Down::Top) | None => Down::under(length("y").unwrap_or(PrintLength::ZERO)),
    };
    let from_edge = styles.clone().find_map(|style| style.sides) == Some(SidesOf::Page);
    Frame {
        wrap,
        across: place
            .map(if from_edge {
                Across::Toward
            } else {
                Across::Side
            })
            .or_else(|| length("x").map(Across::At))
            .unwrap_or(Across::Elsewhere),
        down,
        width: length("width").unwrap_or(PrintLength::ZERO),
        distances: (
            styles
                .clone()
                .find_map(|style| style.left)
                .unwrap_or(PrintLength::ZERO),
            styles
                .clone()
                .find_map(|style| style.right)
                .unwrap_or(PrintLength::ZERO),
        ),
        column,
    }
}
