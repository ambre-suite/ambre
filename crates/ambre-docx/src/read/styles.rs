//! The styles part and the numbering part.

use std::collections::BTreeMap;

use crate::model::{ListKind, NumberFormat};
use crate::read::state::{Exactness, ListLevel, RunProps, StyleDef};
use crate::read::values::alignment;
use crate::xml::{Element, Ns};

pub(super) fn read_styles(root: &Element) -> BTreeMap<String, StyleDef> {
    root.elements()
        .filter(|e| e.is(Ns::W, "style"))
        .filter_map(|style| {
            let id = style.w_attr("styleId")?.to_owned();
            let name = style
                .child(Ns::W, "name")
                .and_then(|n| n.w_attr("val"))
                .unwrap_or(&id)
                .to_ascii_lowercase();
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
                run: style
                    .child(Ns::W, "rPr")
                    .map(RunProps::read)
                    .unwrap_or_default(),
                structural,
                name,
            };
            Some((id, def))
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
                *slot = Some(list_level(format));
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
        },
        _ => ListLevel {
            kind: Some(ListKind::Numbered(NumberFormat::Decimal)),
            exact: Exactness::Approximated,
        },
    }
}
