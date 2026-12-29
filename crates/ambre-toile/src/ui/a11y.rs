// ambre-toile/src/ui/a11y.rs
// ============================================================================
// What a screen reader hears of the board (`ambre-spec-accessibility.md`,
// `CHROME-023`). The focused unit of a board is its selection: one element
// is announced by its kind and its text, several by their count.
//
// Pure text -- host-tested, no `cfg(wasm32)`, no DOM. The view writes the
// result into the shared live region.
// ============================================================================

use super::walk::BoardWords;
use crate::message::{
    BoardChart, Body, DisplayElement, DisplayGeom, DisplayViewport, ElementKind, FlowShape,
    ShapeKind,
};
use ambre_bus::DocType;
use ambre_core::Validated;
use ambre_core::id::{Connector, Element, Id};
use ambre_core::index::Len;

/// The longest text an announcement carries. A sticky holding a page of notes
/// is announced by its start, not read whole on every click.
const TEXT_LIMIT: Len<ambre_core::Char> = Len::<ambre_core::Char>::new(120);

/// The announcement for `selection`, given the display data of its elements.
/// One element whose data has not arrived yet is not announced: the data
/// follows within a round trip, and the view announces then.
#[must_use]
pub fn selection_announcement(
    selection: &[Id<Element>],
    data: &[DisplayElement],
) -> Option<String> {
    match selection {
        [] => Some(ambre_commands::tr!("Nothing selected").to_owned()),
        [id] => data.iter().find(|e| e.id == *id).map(element_announcement),
        many => Some(ambre_commands::trf!("{} elements selected", many.len())),
    }
}

/// The words of a chart: the ones the user wrote, else the ones built from its
/// values (`CHART-027`, `CHART-028`).
fn chart_words(chart: &BoardChart) -> String {
    let written = chart.description.as_str().trim();
    if written.is_empty() {
        ambre_chart_panel::built(&chart.drawing, &BoardWords::new(chart))
    } else {
        written.to_owned()
    }
}

/// The announcement for selected arrows alone (`TOILE-UI-562`), or `None` when
/// the board shows none of them. One arrow is read with its caption.
#[must_use]
pub fn arrows_announcement(arrows: &[Id<Connector>], display: &DisplayViewport) -> Option<String> {
    let [id] = arrows else {
        return Some(ambre_commands::trf!("{} arrows selected", arrows.len()));
    };
    let arrow = super::arrow::shown(display, id)?;
    let mut out = ambre_commands::tr!("Arrow").to_owned();
    if !arrow.label.trim().is_empty() {
        out.push_str(", ");
        out.extend(arrow.label.trim().chars().take(TEXT_LIMIT.to_usize()));
    }
    Some(out)
}

/// One element: its kind, its text when it carries one, and its lock.
fn element_announcement(element: &DisplayElement) -> String {
    let mut out = match &element.geom {
        DisplayGeom::Chart(chart) => chart_words(chart),
        _ => kind_name(element).to_owned(),
    };
    if let Some(text) = element_text(&element.geom).filter(|t| !t.trim().is_empty()) {
        out.push_str(", ");
        out.extend(text.trim().chars().take(TEXT_LIMIT.to_usize()));
    }
    if element.locked == crate::message::LockState::Locked {
        out.push_str(ambre_commands::tr!(", locked"));
    }
    out
}

fn kind_name(element: &DisplayElement) -> &'static str {
    match element.kind {
        ElementKind::Sticky => ambre_commands::tr!("Sticky note"),
        ElementKind::Shape(ShapeKind::Rect) => ambre_commands::tr!("Rectangle"),
        ElementKind::Shape(ShapeKind::Ellipse) => ambre_commands::tr!("Ellipse"),
        ElementKind::Shape(ShapeKind::Triangle) => ambre_commands::tr!("Triangle"),
        ElementKind::Shape(ShapeKind::Flow(FlowShape::Diamond)) => ambre_commands::tr!("Diamond"),
        ElementKind::Shape(ShapeKind::Flow(FlowShape::Parallelogram)) => {
            ambre_commands::tr!("Parallelogram")
        }
        ElementKind::Shape(ShapeKind::Flow(FlowShape::Cylinder)) => ambre_commands::tr!("Cylinder"),
        ElementKind::Shape(ShapeKind::Flow(FlowShape::Hexagon)) => ambre_commands::tr!("Hexagon"),
        ElementKind::Shape(ShapeKind::Line) => ambre_commands::tr!("Line"),
        ElementKind::Shape(ShapeKind::Path) => ambre_commands::tr!("Path"),
        ElementKind::Text => ambre_commands::tr!("Text"),
        ElementKind::Image => ambre_commands::tr!("Image"),
        ElementKind::Frame => ambre_commands::tr!("Frame"),
        ElementKind::Group => ambre_commands::tr!("Group"),
        ElementKind::Drawing => ambre_commands::tr!("Drawing"),
        ElementKind::Embed => ambre_commands::tr!("Web page"),
        ElementKind::Chart => ambre_commands::tr!("Chart"),
        ElementKind::DocEmbed => match element.geom {
            DisplayGeom::DocEmbed {
                doc_type: DocType::Trame,
                ..
            } => ambre_commands::tr!("Embedded spreadsheet"),
            DisplayGeom::DocEmbed {
                doc_type: DocType::Toile,
                ..
            } => ambre_commands::tr!("Embedded whiteboard"),
            _ => ambre_commands::tr!("Embedded document"),
        },
    }
}

/// The text a reader is owed: a note's or a text's body, a shape's label, a
/// frame's title, a web page's address. The other kinds carry none.
fn element_text(geom: &DisplayGeom) -> Option<&str> {
    match geom {
        DisplayGeom::Frame(s) => Some(s),
        DisplayGeom::Embed(url) => url.as_ref().map(Validated::as_str),
        geom => geom.body().map(Body::text),
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "a11y_tests.rs"]
mod tests;
