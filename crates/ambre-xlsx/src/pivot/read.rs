//! The pivot tables of an Excel file. The reader takes the settings Ambre has
//! too. One that uses anything else is left to its figures, which stand in the
//! cells. The workbook then says whether the settings give those figures.

use ambre_core::index::{Len, Pos};

use super::groups::compare;
use super::model::{
    FileFigure, FilePivot, FileSource, Grown, LabelOrder, PivotCol, PivotField, PivotLabel,
    PivotOrigin, PivotPart, PivotTotals, PivotValue, Shares,
};
use crate::XlsxError;
use crate::cellref::{CellRange, Col};
use crate::opc::{Package, PartName, RelTarget};
use crate::read::{is_kind, iso_to_serial, tree};
use crate::xml::Element;

/// The table of the part `name`, `None` when Ambre lacks what it uses.
pub(crate) fn read_table(
    package: &mut Package<'_>,
    name: &PartName,
) -> Result<Option<FilePivot>, XlsxError> {
    let rels = package.relationships(name).map_err(XlsxError::Package)?;
    let cache = rels.iter().find_map(|rel| match &rel.target {
        RelTarget::Part(part) if is_kind(rel, "pivotCacheDefinition") => Some(part.clone()),
        _ => None,
    });
    let Some(cache) = cache else {
        return Ok(None);
    };
    let (Some(table), Some(cache)) = (tree(package, name)?, tree(package, &cache)?) else {
        return Ok(None);
    };
    Ok(table_of(&table, &cache))
}

fn is_on(element: &Element, name: &str, absent: Switch) -> bool {
    match element.attr(name) {
        Some(held) => held == "1" || held == "true",
        None => absent == Switch::On,
    }
}

/// What an absent attribute means.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Switch {
    On,
    Off,
}

/// What the definition calls a field: a column of the source, and what the
/// field reads of it.
#[derive(Clone, Copy)]
struct Named {
    column: Pos<PivotCol>,
    part: PivotPart,
}

pub(super) fn table_of(table: &Element, cache: &Element) -> Option<FilePivot> {
    let source = cache.child("cacheSource")?.child("worksheetSource")?;
    // A name, a table and another workbook are sources Ambre has not.
    if source.attr("name").is_some() || source.attr("id").is_some() {
        return None;
    }
    let range = CellRange::parse(source.attr("ref")?)?;
    let cached: Vec<&Element> = cache.child("cacheFields")?.children("cacheField").collect();
    let fields: Vec<&Element> = table.child("pivotFields")?.children("pivotField").collect();
    if table.child("filters").is_some() || cache.child("calculatedItems").is_some() {
        return None;
    }
    let field = |at: &str, order: LabelOrder| {
        let named = named(&cached, range, at)?;
        Some(PivotField {
            column: named.column,
            part: named.part,
            order,
        })
    };
    let area = |tag: &str| -> Option<Vec<PivotField>> {
        let listed = table.child(tag).into_iter();
        listed
            .flat_map(|list| list.children("field"))
            .filter(|one| one.attr("x") != Some("-2"))
            .map(|one| {
                let at = one.attr("x")?;
                let place = at.parse::<usize>().ok()?;
                let held = *fields.get(place)?;
                if held.child("autoSortScope").is_some() {
                    return None;
                }
                let order = match held.attr("sortType") {
                    Some("descending") => LabelOrder::Descending,
                    Some("ascending") => LabelOrder::Ascending,
                    _ => listed_order(held, cached.get(place)?),
                };
                field(at, order)
            })
            .collect()
    };
    let values = table
        .child("dataFields")?
        .children("dataField")
        .map(|value| {
            let of = named(&cached, range, value.attr("fld")?)?;
            if of.part != PivotPart::Whole || value.child("extLst").is_some() {
                return None;
            }
            Some(PivotValue {
                column: of.column,
                figure: match value.attr("subtotal").unwrap_or("sum") {
                    "sum" => FileFigure::Sum,
                    "count" => FileFigure::Count,
                    "average" => FileFigure::Average,
                    "min" => FileFigure::Smallest,
                    "max" => FileFigure::Largest,
                    _ => return None,
                },
                share: match value.attr("showDataAs").unwrap_or("normal") {
                    "normal" => Shares::Off,
                    "percentOfTotal" => Shares::OfTotal,
                    _ => return None,
                },
                title: value.attr("name").unwrap_or_default().to_owned(),
            })
        })
        .collect::<Option<Vec<PivotValue>>>()?;
    let mut left_out = Vec::new();
    for (at, held) in fields.iter().enumerate() {
        if held.attr("axis").is_none() {
            continue;
        }
        let out = left_out_of(table, held, *cached.get(at)?, at)?;
        if !out.is_empty() {
            let of = named(&cached, range, &at.to_string())?;
            if of.part != PivotPart::Whole {
                return None;
            }
            left_out.extend(out.into_iter().map(|label| (of.column, label)));
        }
    }
    let totals = if is_on(table, "rowGrandTotals", Switch::On)
        || is_on(table, "colGrandTotals", Switch::On)
    {
        PivotTotals::Shown
    } else {
        PivotTotals::Hidden
    };
    Some(FilePivot {
        shown: CellRange::parse(table.child("location")?.attr("ref")?)?,
        source: FileSource {
            sheet: source.attr("sheet")?.to_owned(),
            range,
            counted: range,
            grown: Grown::No,
        },
        rows: area("rowFields")?,
        across: area("colFields")?,
        values,
        left_out,
        totals,
        origin: PivotOrigin::Elsewhere,
        styled: Vec::new(),
    })
}

/// The order of the items of a field that names none: a person placed them,
/// and LibreOffice writes each order so. A list in neither order reads as the
/// usual one, and the figures of the file then stand elsewhere.
fn listed_order(field: &Element, cached: &Element) -> LabelOrder {
    let shared = cached.child("sharedItems").map(Element::all_children);
    let label = |item: &Element| {
        let place = item.attr("x")?.parse::<usize>().ok()?;
        label_of(shared?.get(place)?).filter(|label| *label != PivotLabel::Empty)
    };
    let items = field.child("items").into_iter();
    let labels: Vec<PivotLabel> = items
        .flat_map(|items| items.children("item"))
        .filter_map(label)
        .collect();
    match (labels.first(), labels.last()) {
        (Some(first), Some(last)) if compare(first, last, LabelOrder::Ascending).is_gt() => {
            LabelOrder::Descending
        }
        _ => LabelOrder::Ascending,
    }
}

/// The column of the source the field `at` reads. A field that groups the
/// dates of another one reads a part of them.
fn named(cached: &[&Element], source: CellRange, at: &str) -> Option<Named> {
    let own = at.parse::<usize>().ok()?;
    let field = *cached.get(own)?;
    let grouped = field.child("fieldGroup");
    let range = grouped.and_then(|group| group.child("rangePr"));
    let (at, part) = match (grouped, range) {
        (None, _) => (own, PivotPart::Whole),
        // The field of the dates themselves, whose parts other fields read.
        (Some(group), None) if group.attr("base").is_none() => (own, PivotPart::Whole),
        (Some(_), None) => return None,
        (Some(group), Some(range)) => {
            let part = match range.attr("groupBy")? {
                "years" => PivotPart::Year,
                "quarters" => PivotPart::Quarter,
                "months" => PivotPart::Month,
                _ => return None,
            };
            let base = group.attr("base").and_then(|base| base.parse().ok());
            (base.unwrap_or(own), part)
        }
    };
    let base = *cached.get(at)?;
    if base.attr("formula").is_some() || !is_on(base, "databaseField", Switch::On) {
        return None;
    }
    let columns = source.last().col.len_from(source.first().col) + Len::<Col>::ONE;
    let column = u32::try_from(at).ok().filter(|at| *at < columns.get())?;
    Some(Named {
        column: Pos::new(column),
        part,
    })
}

/// The labels the field `at` leaves out. `None` for one that says what it
/// leaves out in a way Ambre has not.
fn left_out_of(
    table: &Element,
    field: &Element,
    cached: &Element,
    at: usize,
) -> Option<Vec<PivotLabel>> {
    let shared = cached.child("sharedItems").map(Element::all_children);
    let label = |item: &Element| -> Option<PivotLabel> {
        let place = item.attr("x").unwrap_or("0").parse::<usize>().ok()?;
        label_of(shared?.get(place)?)
    };
    let items: Vec<&Element> = field
        .child("items")
        .into_iter()
        .flat_map(|items| items.children("item"))
        // A subtotal, or a label no row holds any more.
        .filter(|item| item.attr("t").is_none() && !is_on(item, "m", Switch::Off))
        .collect();
    let mut pages = table
        .child("pageFields")
        .into_iter()
        .flat_map(|pages| pages.children("pageField"));
    let at = at.to_string();
    let chosen = pages
        .find(|page| page.attr("fld") == Some(at.as_str()))
        .and_then(|page| page.attr("item"));
    if let Some(chosen) = chosen {
        let chosen = chosen.parse::<usize>().ok()?;
        let others = items
            .iter()
            .enumerate()
            .filter(|(place, _)| *place != chosen);
        return others.map(|(_, item)| label(item)).collect();
    }
    let hidden = items.iter().filter(|item| is_on(item, "h", Switch::Off));
    hidden.map(|item| label(item)).collect()
}

fn label_of(held: &Element) -> Option<PivotLabel> {
    let value = held.attr("v");
    Some(match held.name() {
        "s" => match value? {
            "" => PivotLabel::Empty,
            text => PivotLabel::Text(text.to_owned()),
        },
        "n" => PivotLabel::Number(value?.parse().ok()?),
        "b" => PivotLabel::Boolean(value? == "1" || value? == "true"),
        "d" => PivotLabel::Number(iso_to_serial(value?)?.get()),
        "e" => PivotLabel::Error(value?.to_owned()),
        "m" => PivotLabel::Empty,
        _ => return None,
    })
}
