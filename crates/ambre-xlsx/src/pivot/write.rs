//! The pivot tables Excel keeps alive: the definition of each one, and that
//! of the cells it reads. Excel works the figures out when it opens the file,
//! so no copy of the source leaves with them.

use super::groups::{Groups, Kept, Labels, Line, steps};
use super::model::{FileFigure, FilePivot, LabelOrder, PivotLabel, PivotTotals, Shares};
use crate::XlsxError;
use crate::cellref::CellRef;
use crate::model::{Sheet, Workbook};
use crate::opc::{PackageWriter, PartName, RelId, RelKind, RelTarget, XmlWriter};
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::write::part;

const MAIN_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const TABLE_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotTable+xml";
const CACHE_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml";
const TABLE_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable");
const CACHE_REL: RelKind = RelKind::new(
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheDefinition",
);

/// The sources the workbook part names, one for each table.
#[derive(Default)]
pub(crate) struct PivotParts(Vec<RelId>);

impl PivotParts {
    /// The element of the workbook part that names them, empty for none.
    pub(crate) fn element(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let caches: String = (1..)
            .zip(&self.0)
            .map(|(n, id)| format!("<pivotCache cacheId=\"{n}\" r:id=\"{}\"/>", id.as_str()))
            .collect();
        format!("<pivotCaches>{caches}</pivotCaches>")
    }
}

/// Add the tables of `sheet` that Excel lays out as Ambre does. The part `on`
/// of the sheet and the part `main` of the workbook name them. The others
/// leave as their figures, and `report` counts them.
pub(crate) fn write_tables(
    package: &mut PackageWriter,
    (main, on): (&PartName, &PartName),
    workbook: &Workbook,
    sheet: &Sheet,
    parts: &mut PivotParts,
    report: &mut Report,
) -> Result<(), XlsxError> {
    for pivot in &sheet.pivots {
        let Some(groups) = Groups::of(workbook, &sheet.cells, pivot) else {
            report.record(XlsxConstruct::PivotTable, Outcome::Approximated);
            continue;
        };
        let number = parts.0.len() + 1;
        let cache = part(&format!("xl/pivotCache/pivotCacheDefinition{number}.xml"))?;
        let table = part(&format!("xl/pivotTables/pivotTable{number}.xml"))?;
        package.part(
            cache.clone(),
            Some(CACHE_TYPE),
            cache_xml(pivot, &groups).finish(),
        );
        let number = number.to_string();
        let xml = table_xml(pivot, &groups, &number).finish();
        package.part(table.clone(), Some(TABLE_TYPE), xml);
        package.relate(&table, CACHE_REL, RelTarget::Part(cache.clone()));
        package.relate(on, TABLE_REL, RelTarget::Part(table));
        let id = package.relate(main, CACHE_REL, RelTarget::Part(cache));
        parts.0.push(id);
        report.record(XlsxConstruct::PivotTable, Outcome::Carried);
    }
    Ok(())
}

/// The part that says what the table reads.
pub(super) fn cache_xml(pivot: &FilePivot, groups: &Groups) -> XmlWriter {
    let mut out = XmlWriter::new();
    out.open(
        "pivotCacheDefinition",
        &[
            ("xmlns", MAIN_NS),
            ("xmlns:r", REL_NS),
            ("saveData", "0"),
            ("refreshOnLoad", "1"),
            ("createdVersion", "6"),
            ("refreshedVersion", "6"),
            ("minRefreshableVersion", "3"),
        ],
    );
    out.open("cacheSource", &[("type", "worksheet")]);
    let source = &pivot.source;
    out.empty(
        "worksheetSource",
        &[
            ("ref", &source.counted.to_string()),
            ("sheet", &source.sheet),
        ],
    );
    out.close("cacheSource");
    out.open(
        "cacheFields",
        &[("count", &groups.titles.len().to_string())],
    );
    for (column, title) in groups.titles.iter().enumerate() {
        out.open("cacheField", &[("name", title), ("numFmtId", "0")]);
        let column = ambre_core::index::Pos::from_usize(column);
        match groups.of_column(column) {
            Some(labels) => shared_items(&mut out, labels),
            None => out.empty("sharedItems", &[]),
        }
        out.close("cacheField");
    }
    out.close("cacheFields");
    out.close("pivotCacheDefinition");
    out
}

/// The labels of a column, and what kinds of cells it holds.
fn shared_items(out: &mut XmlWriter, labels: &Labels) {
    let holds = |test: fn(&PivotLabel) -> bool| labels.list.iter().any(|one| test(&one.label));
    let numbers: Vec<f64> = labels
        .list
        .iter()
        .filter_map(|one| match one.label {
            PivotLabel::Number(n) => Some(n),
            _ => None,
        })
        .collect();
    let texts = holds(|label| matches!(label, PivotLabel::Text(_)));
    let blank = holds(|label| *label == PivotLabel::Empty);
    let others = holds(|label| matches!(label, PivotLabel::Boolean(_) | PivotLabel::Error(_)));
    let count = labels.list.len().to_string();
    let least = numbers
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min)
        .to_string();
    let most = numbers
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
        .to_string();
    let mut attrs: Vec<(&str, &str)> = Vec::new();
    if !numbers.is_empty() && !texts && !others {
        if !blank {
            attrs.push(("containsSemiMixedTypes", "0"));
        }
        attrs.push(("containsString", "0"));
    }
    if blank {
        attrs.push(("containsBlank", "1"));
    }
    if !numbers.is_empty() {
        if texts || others {
            attrs.push(("containsMixedTypes", "1"));
        }
        attrs.push(("containsNumber", "1"));
        if numbers.iter().all(|n| n.fract() == 0.0) {
            attrs.push(("containsInteger", "1"));
        }
        attrs.extend([("minValue", least.as_str()), ("maxValue", most.as_str())]);
    } else if others && texts {
        attrs.push(("containsMixedTypes", "1"));
    }
    attrs.push(("count", &count));
    out.open("sharedItems", &attrs);
    for one in &labels.list {
        match &one.label {
            PivotLabel::Number(n) => out.empty("n", &[("v", &n.to_string())]),
            PivotLabel::Text(text) => out.empty("s", &[("v", text)]),
            PivotLabel::Boolean(b) => out.empty("b", &[("v", if *b { "1" } else { "0" })]),
            PivotLabel::Error(error) => out.empty("e", &[("v", error)]),
            PivotLabel::Empty => out.empty("m", &[]),
        }
    }
    out.close("sharedItems");
}

/// The part that says how the table groups what it reads.
pub(super) fn table_xml(pivot: &FilePivot, groups: &Groups, number: &str) -> XmlWriter {
    let shown = |yes: bool| if yes { "1" } else { "0" };
    let totals = shown(pivot.totals == PivotTotals::Shown);
    let mut out = XmlWriter::new();
    out.open(
        "pivotTableDefinition",
        &[
            ("xmlns", MAIN_NS),
            ("name", &format!("PivotTable{number}")),
            ("cacheId", number),
            ("applyNumberFormats", "0"),
            ("applyBorderFormats", "0"),
            ("applyFontFormats", "0"),
            ("applyPatternFormats", "0"),
            ("applyAlignmentFormats", "0"),
            ("applyWidthHeightFormats", "1"),
            ("dataCaption", "Values"),
            ("updatedVersion", "6"),
            ("minRefreshableVersion", "3"),
            ("useAutoFormatting", "1"),
            ("rowGrandTotals", totals),
            ("colGrandTotals", totals),
            ("itemPrintTitles", "1"),
            ("createdVersion", "6"),
            ("indent", "0"),
            ("compact", "0"),
            ("compactData", "0"),
            ("outline", "1"),
            ("outlineData", "1"),
            ("multipleFieldFilters", "0"),
        ],
    );
    let filters: Vec<&Labels> = groups
        .labels
        .iter()
        .filter(|labels| !groups_by(pivot, labels))
        .collect();
    location(&mut out, pivot, filters.len());
    out.open(
        "pivotFields",
        &[("count", &groups.titles.len().to_string())],
    );
    for column in 0..groups.titles.len() {
        let column = ambre_core::index::Pos::from_usize(column);
        field_xml(&mut out, pivot, column, groups.of_column(column));
    }
    out.close("pivotFields");

    let row_fields = pivot
        .rows
        .iter()
        .map(|field| field.column.get().to_string());
    list(&mut out, ("rowFields", "field"), "x", row_fields.collect());
    let mut down = Vec::new();
    for (shared, own) in steps(&groups.down) {
        down.extend(own.iter().enumerate().map(|(at, label)| Item::Group {
            same: shared.len() + at,
            own: vec![*label],
        }));
    }
    down.extend((pivot.totals == PivotTotals::Shown).then_some(Item::Total));
    items(&mut out, "rowItems", &down);

    let mut across: Vec<Item> = Vec::new();
    if pivot.across.is_empty() {
        if pivot.values.len() > 1 {
            // The figures stand side by side as a field of their own.
            list(&mut out, ("colFields", "field"), "x", vec!["-2".to_owned()]);
            across.extend((0..pivot.values.len()).map(Item::Figure));
        } else {
            across.push(Item::Only);
        }
    } else {
        let columns = pivot
            .across
            .iter()
            .map(|field| field.column.get().to_string());
        list(&mut out, ("colFields", "field"), "x", columns.collect());
        across.extend(steps(&groups.across).map(|(shared, own)| Item::Group {
            same: shared.len(),
            own: own.to_vec(),
        }));
        across.extend((pivot.totals == PivotTotals::Shown).then_some(Item::Total));
    }
    items(&mut out, "colItems", &across);

    if !filters.is_empty() {
        out.open("pageFields", &[("count", &filters.len().to_string())]);
        for labels in &filters {
            let column = labels.column.get().to_string();
            out.empty("pageField", &[("fld", &column), ("hier", "-1")]);
        }
        out.close("pageFields");
    }
    out.open("dataFields", &[("count", &pivot.values.len().to_string())]);
    for value in &pivot.values {
        let column = value.column.get().to_string();
        let mut attrs = vec![("name", value.title.as_str()), ("fld", &column)];
        let figure = match value.figure {
            FileFigure::Sum => None,
            FileFigure::Count => Some("count"),
            FileFigure::Average => Some("average"),
            FileFigure::Smallest => Some("min"),
            FileFigure::Largest => Some("max"),
        };
        attrs.extend(figure.map(|figure| ("subtotal", figure)));
        if value.share == Shares::OfTotal {
            attrs.push(("showDataAs", "percentOfTotal"));
        }
        attrs.extend([("baseField", "0"), ("baseItem", "0")]);
        if value.share == Shares::OfTotal {
            attrs.push(("numFmtId", "10"));
        }
        out.empty("dataField", &attrs);
    }
    out.close("dataFields");
    out.empty(
        "pivotTableStyleInfo",
        &[
            ("name", "PivotStyleLight16"),
            ("showRowHeaders", "1"),
            ("showColHeaders", "1"),
            ("showRowStripes", "0"),
            ("showColStripes", "0"),
            ("showLastColumn", "1"),
        ],
    );
    out.close("pivotTableDefinition");
    out
}

/// Whether the column of `labels` is a field of the rows or of the columns.
fn groups_by(pivot: &FilePivot, labels: &Labels) -> bool {
    let mut fields = pivot.rows.iter().chain(&pivot.across);
    fields.any(|field| field.column == labels.column)
}

fn location(out: &mut XmlWriter, pivot: &FilePivot, filters: usize) {
    let side_by_side = pivot.across.is_empty() && pivot.values.len() > 1;
    let first_data = (pivot.across.len() + 1).to_string();
    let leads = pivot.rows.len().to_string();
    let filters = filters.to_string();
    let (first, last): (CellRef, CellRef) = (pivot.shown.first(), pivot.shown.last());
    let shown = format!("{first}:{last}");
    let mut attrs = vec![
        ("ref", shown.as_str()),
        ("firstHeaderRow", if side_by_side { "0" } else { "1" }),
        ("firstDataRow", &first_data),
        ("firstDataCol", &leads),
    ];
    if filters != "0" {
        attrs.extend([("rowPageCount", filters.as_str()), ("colPageCount", "1")]);
    }
    out.empty("location", &attrs);
}

/// One column of the source as the table uses it.
fn field_xml(
    out: &mut XmlWriter,
    pivot: &FilePivot,
    column: ambre_core::index::Pos<super::PivotCol>,
    labels: Option<&Labels>,
) {
    let is_row = pivot.rows.iter().any(|field| field.column == column);
    let is_across = pivot.across.iter().any(|field| field.column == column);
    let mut attrs: Vec<(&str, &str)> = Vec::new();
    if labels.is_some() {
        attrs.push((
            "axis",
            match (is_row, is_across) {
                (true, _) => "axisRow",
                (_, true) => "axisCol",
                _ => "axisPage",
            },
        ));
    }
    if pivot.values.iter().any(|value| value.column == column) {
        attrs.push(("dataField", "1"));
    }
    attrs.push(("compact", "0"));
    let Some(labels) = labels else {
        attrs.push(("showAll", "0"));
        out.empty("pivotField", &attrs);
        return;
    };
    if !is_row && !is_across {
        attrs.push(("multipleItemSelectionAllowed", "1"));
    }
    attrs.push(("showAll", "0"));
    if is_row || is_across {
        let order = match labels.order {
            LabelOrder::Ascending => "ascending",
            LabelOrder::Descending => "descending",
        };
        attrs.push(("sortType", order));
    }
    // Ambre shows a subtotal on the line of a group, and none in a column.
    let subtotal = is_row && pivot.totals == PivotTotals::Shown;
    if !subtotal {
        attrs.push(("defaultSubtotal", "0"));
    }
    out.open("pivotField", &attrs);
    let count = labels.list.len() + usize::from(subtotal);
    out.open("items", &[("count", &count.to_string())]);
    for (at, one) in labels.list.iter().enumerate() {
        let at = at.to_string();
        let mut attrs = Vec::new();
        if one.kept == Kept::LeftOut {
            attrs.push(("h", "1"));
        }
        attrs.push(("x", at.as_str()));
        out.empty("item", &attrs);
    }
    if subtotal {
        out.empty("item", &[("t", "default")]);
    }
    out.close("items");
    out.close("pivotField");
}

/// One line of the rows, or one column of the figures.
enum Item {
    /// A group: the fields it shares with the one before, then its own labels.
    Group {
        same: usize,
        own: Line,
    },
    Figure(usize),
    /// The one column of a table with one figure.
    Only,
    Total,
}

fn items(out: &mut XmlWriter, tag: &str, items: &[Item]) {
    out.open(tag, &[("count", &items.len().to_string())]);
    let place = |out: &mut XmlWriter, at: usize| match at {
        0 => out.empty("x", &[]),
        at => out.empty("x", &[("v", &at.to_string())]),
    };
    for item in items {
        match item {
            Item::Only => {
                out.empty("i", &[]);
                continue;
            }
            Item::Total => {
                out.open("i", &[("t", "grand")]);
                place(out, 0);
            }
            Item::Figure(at) => {
                match at {
                    0 => out.open("i", &[]),
                    at => out.open("i", &[("i", &at.to_string())]),
                }
                place(out, *at);
            }
            Item::Group { same, own } => {
                match same {
                    0 => out.open("i", &[]),
                    same => out.open("i", &[("r", &same.to_string())]),
                }
                for at in own {
                    place(out, at.to_usize());
                }
            }
        }
        out.close("i");
    }
    out.close(tag);
}

/// A list of elements that hold one attribute each.
fn list(out: &mut XmlWriter, (tag, one): (&str, &str), name: &str, values: Vec<String>) {
    out.open(tag, &[("count", &values.len().to_string())]);
    for value in &values {
        out.empty(one, &[(name, value)]);
    }
    out.close(tag);
}
