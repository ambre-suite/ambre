//! The styles part and the numbering part.

use std::collections::BTreeMap;

use crate::model::{
    KeepLines, KeepNext, LineSpacing, ListKind, NumberFormat, ParagraphFormat, RunFormat,
    WidowControl, WordStyle, WordStyleKind,
};
use crate::read::state::{Exactness, ListLevel, RunProps, StyleDef};
use crate::read::values::{alignment, on_off, twips};
use crate::xml::{Element, Ns};
use ambre_core::Flag as _;

pub(super) fn read_styles(root: &Element) -> BTreeMap<String, StyleDef> {
    root.elements()
        .filter(|e| e.is(Ns::W, "style"))
        .filter_map(|style| {
            let id = style.w_attr("styleId")?.to_owned();
            let spelled = style
                .child(Ns::W, "name")
                .and_then(|n| n.w_attr("val"))
                .unwrap_or(&id)
                .to_owned();
            let name = spelled.to_ascii_lowercase();
            let kind = match style.w_attr("type") {
                None | Some("paragraph") => Some(WordStyleKind::Paragraph),
                Some("character") => Some(WordStyleKind::Character),
                Some(_) => None,
            };
            let paragraph = style.child(Ns::W, "pPr");
            let structural = matches!(
                name.as_str(),
                "hyperlink"
                    | "followedhyperlink"
                    | "footnote reference"
                    | "endnote reference"
                    | "annotation reference"
                    | "comment reference"
                    | "internet link"
                    | "footnote anchor"
                    | "endnote anchor"
            );
            let def = StyleDef {
                based_on: style
                    .child(Ns::W, "basedOn")
                    .and_then(|b| b.w_attr("val"))
                    .map(str::to_owned),
                next: style
                    .child(Ns::W, "next")
                    .and_then(|n| n.w_attr("val"))
                    .map(str::to_owned),
                outline: paragraph
                    .and_then(|p| p.child(Ns::W, "outlineLvl"))
                    .and_then(|o| o.w_attr("val"))
                    .and_then(|v| v.parse().ok()),
                numbering: paragraph.and_then(|p| p.child(Ns::W, "numPr")).map(|n| {
                    (
                        n.child(Ns::W, "numId")
                            .and_then(|e| e.w_attr("val"))
                            .map(str::to_owned),
                        n.child(Ns::W, "ilvl")
                            .and_then(|e| e.w_attr("val"))
                            .map(str::to_owned),
                    )
                }),
                align: paragraph
                    .and_then(|p| p.child(Ns::W, "jc"))
                    .and_then(|jc| jc.w_attr("val"))
                    .and_then(alignment),
                tabs: crate::read::tabs::read_tabs(paragraph),
                contextual: contextual(paragraph),
                kind,
                linked: style
                    .child(Ns::W, "link")
                    .and_then(|l| l.w_attr("val"))
                    .map(str::to_owned),
                paragraph: paragraph_format(paragraph),
                spelled,
                run: style
                    .child(Ns::W, "rPr")
                    .map(RunProps::read)
                    .unwrap_or_default(),
                structural,
                table: crate::read::table_look::TableLook::read(style),
                name,
            };
            Some((id, def))
        })
        .collect()
}

/// Whether a `w:pPr` turns contextual spacing on or off, `None` when it
/// says nothing (`ambre-spec-prose-import-export.md section 3`).
pub(super) fn contextual(properties: Option<&Element>) -> Option<bool> {
    properties
        .and_then(|p| p.child(Ns::W, "contextualSpacing"))
        .map(|e| on_off(e.w_attr("val")))
}

/// The paragraph properties a `w:pPr` sets: each one read, or left unset.
/// A hanging indent reads as a negative first-line indent.
pub(super) fn paragraph_format(properties: Option<&Element>) -> ParagraphFormat {
    let Some(properties) = properties else {
        return ParagraphFormat::default();
    };
    let indent = properties.child(Ns::W, "ind");
    let length = |name: &str, alias: &str| {
        indent.and_then(|i| twips(i.w_attr(name).or_else(|| i.w_attr(alias))))
    };
    let first = indent.and_then(|i| {
        twips(i.w_attr("firstLine")).or_else(|| twips(i.w_attr("hanging")).map(|hanging| -hanging))
    });
    let spacing = properties.child(Ns::W, "spacing");
    let toggle = |name: &str| {
        properties
            .child(Ns::W, name)
            .map(|e| on_off(e.w_attr("val")))
    };
    ParagraphFormat {
        align: properties
            .child(Ns::W, "jc")
            .and_then(|jc| jc.w_attr("val"))
            .and_then(alignment),
        indent_left: length("left", "start"),
        indent_right: length("right", "end"),
        indent_first: first,
        space_before: spacing.and_then(|s| twips(s.w_attr("before"))),
        space_after: spacing.and_then(|s| twips(s.w_attr("after"))),
        keep_next: toggle("keepNext").map(KeepNext::from_bool),
        keep_lines: toggle("keepLines").map(KeepLines::from_bool),
        widow_control: toggle("widowControl").map(WidowControl::from_bool),
        line: spacing.and_then(line_spacing),
    }
}

/// The line spacing `w:spacing` sets: `w:line` read by its `w:lineRule`,
/// `auto` when the rule is absent.
fn line_spacing(spacing: &Element) -> Option<LineSpacing> {
    let height = twips(spacing.w_attr("line"))?;
    Some(match spacing.w_attr("lineRule") {
        Some("exact") => LineSpacing::Exact(height),
        Some("atLeast") => LineSpacing::AtLeast(height),
        _ => LineSpacing::Auto(height),
    })
}

/// The run and the paragraph defaults of `w:docDefaults`. The run takes
/// over them the run properties of the default paragraph style. Word sets
/// the text of a paragraph of no style that way (`ambre-spec-prose-import-export.md section 3`).
/// The style's paragraph format stays with the style, which carries it.
pub(super) fn read_defaults(root: &Element) -> (RunFormat, ParagraphFormat) {
    let defaults = root.child(Ns::W, "docDefaults");
    let mut run = defaults
        .and_then(|d| d.child(Ns::W, "rPrDefault"))
        .and_then(|d| d.child(Ns::W, "rPr"))
        .map(RunProps::read)
        .unwrap_or_default();
    let paragraph = paragraph_format(
        defaults
            .and_then(|d| d.child(Ns::W, "pPrDefault"))
            .and_then(|d| d.child(Ns::W, "pPr")),
    );
    let normal = root.elements().find(|style| {
        style.is(Ns::W, "style")
            && matches!(style.w_attr("type"), None | Some("paragraph"))
            && style
                .w_attr("default")
                .is_some_and(|value| on_off(Some(value)))
    });
    if let Some(props) = normal.and_then(|normal| normal.child(Ns::W, "rPr")) {
        run.overlay(&RunProps::read(props));
    }
    (run.into_format(), paragraph)
}

/// The paragraph and character styles of the model: each style of a kind it
/// holds, by `w:styleId`. A style that draws a structure, such as a link, is
/// left out: the structure carries it.
pub(super) fn word_styles(
    styles: &BTreeMap<String, StyleDef>,
    numbering: &BTreeMap<String, [Option<ListLevel>; 9]>,
) -> Vec<WordStyle> {
    styles
        .iter()
        .filter(|(_, def)| !def.structural)
        .filter_map(|(id, def)| {
            Some(WordStyle {
                id: id.clone(),
                name: def.spelled.clone(),
                kind: def.kind?,
                based_on: def.based_on.clone(),
                linked: def.linked.clone(),
                next: def.next.clone(),
                // The kind of the level the style names, its own numbering
                // alone. `numId` 0 numbers nothing.
                numbering: def.numbering.as_ref().and_then(|(id, level)| {
                    let level = level
                        .as_deref()
                        .and_then(|l| l.parse::<usize>().ok())
                        .unwrap_or(0);
                    numbering
                        .get(id.as_deref()?)?
                        .get(level)
                        .copied()
                        .flatten()?
                        .kind
                }),
                paragraph: ParagraphFormat {
                    align: def.paragraph.align.or(def.align),
                    ..def.paragraph
                },
                run: def.run.clone().into_format(),
            })
        })
        .collect()
}

pub(super) fn read_numbering(root: &Element) -> BTreeMap<String, [Option<ListLevel>; 9]> {
    let abstracts: BTreeMap<&str, [Option<ListLevel>; 9]> = root
        .elements()
        .filter(|e| e.is(Ns::W, "abstractNum"))
        .filter_map(|definition| {
            let id = definition.w_attr("abstractNumId")?;
            let mut levels = [None; 9];
            for level in definition.elements().filter(|e| e.is(Ns::W, "lvl")) {
                let Some(slot) = level
                    .w_attr("ilvl")
                    .and_then(|l| l.parse::<usize>().ok())
                    .and_then(|at| levels.get_mut(at))
                else {
                    continue;
                };
                let format = level
                    .child(Ns::W, "numFmt")
                    .and_then(|f| f.w_attr("val"))
                    .unwrap_or("decimal");
                let mut read = list_level(format);
                // A text of one number between two characters at most is
                // carried. Another, as `%1.%2.`, draws as approximated.
                let text = level.child(Ns::W, "lvlText").and_then(|t| t.w_attr("val"));
                if let Some(text) = text {
                    read.marker = match read.kind {
                        Some(ListKind::Numbered(_)) => crate::model::MarkerText::of_numbered(text),
                        Some(ListKind::Bullet) => crate::model::MarkerText::of_bullet(text),
                        None => None,
                    };
                    if read.marker.is_none() && read.kind.is_some() {
                        read.exact = Exactness::Approximated;
                    }
                }
                let indents = paragraph_format(level.child(Ns::W, "pPr"));
                read.indent_left = indents.indent_left;
                read.indent_first = indents.indent_first;
                *slot = Some(read);
            }
            Some((id, levels))
        })
        .collect();
    root.elements()
        .filter(|e| e.is(Ns::W, "num"))
        .filter_map(|num| {
            let id = num.w_attr("numId")?.to_owned();
            let definition = num
                .child(Ns::W, "abstractNumId")
                .and_then(|a| a.w_attr("val"))?;
            Some((id, *abstracts.get(definition)?))
        })
        .collect()
}

fn list_level(format: &str) -> ListLevel {
    let exact = |kind| ListLevel {
        kind: Some(kind),
        exact: Exactness::Exact,
        marker: None,
        indent_left: None,
        indent_first: None,
    };
    match format {
        "bullet" => exact(ListKind::Bullet),
        "decimal" => exact(ListKind::Numbered(NumberFormat::Decimal)),
        "lowerLetter" => exact(ListKind::Numbered(NumberFormat::LowerLetter)),
        "upperLetter" => exact(ListKind::Numbered(NumberFormat::UpperLetter)),
        "lowerRoman" => exact(ListKind::Numbered(NumberFormat::LowerRoman)),
        "upperRoman" => exact(ListKind::Numbered(NumberFormat::UpperRoman)),
        "none" => ListLevel {
            kind: None,
            exact: Exactness::Exact,
            marker: None,
            indent_left: None,
            indent_first: None,
        },
        _ => ListLevel {
            kind: Some(ListKind::Numbered(NumberFormat::Decimal)),
            exact: Exactness::Approximated,
            marker: None,
            indent_left: None,
            indent_first: None,
        },
    }
}
