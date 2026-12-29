//! The pivot tables of an OpenDocument spreadsheet, which it calls data
//! pilots. They are read in the words of the Excel form, and written from the same
//! groups.

use ambre_core::Count;
use ambre_core::index::Pos;

use super::Node;
use super::formula::{cited_range, excel_range};
use crate::cellref::{CellRange, CellRef};
use crate::model::{Content, Sheet, Value, Workbook};
use crate::opc::XmlWriter;
use crate::pivot::{
    FileFigure, FilePivot, FileSource, Groups, Grown, Kept, LabelOrder, Labels, PivotCol,
    PivotField, PivotLabel, PivotOrigin, PivotPart, PivotTotals, PivotValue, Shares,
};
use crate::report::{Occurrences, Outcome, Report, XlsxConstruct};

/// The element that lists the tables of `workbook`, empty for none. One that
/// another program lays out another way leaves as its figures, and `report`
/// counts it.
pub(super) fn tables_xml(workbook: &Workbook, report: &mut Report) -> String {
    let mut out = XmlWriter::fragment();
    let mut number = 0;
    for sheet in &workbook.sheets {
        for pivot in &sheet.pivots {
            let cited = |sheet: &str, range: CellRange| {
                cited_range(&format!("'{}'!{range}", sheet.replace('\'', "''")))
            };
            // Two figures side by side take a line more over them in Calc.
            let groups =
                Groups::of(workbook, &sheet.cells, pivot).filter(|_| pivot.values.len() == 1);
            let covered = groups
                .as_ref()
                .and_then(|groups| with_filters(pivot, groups));
            let written = groups
                .zip(covered.and_then(|range| cited(sheet.name.as_str(), range)))
                .zip(cited(&pivot.source.sheet, pivot.source.counted));
            let Some(((groups, shown), source)) = written else {
                report.record(XlsxConstruct::PivotTable, Outcome::Approximated);
                continue;
            };
            if number == 0 {
                out.open("table:data-pilot-tables", &[]);
            }
            number += 1;
            table_xml(&mut out, pivot, &groups, (number, &shown, &source));
            report.record(XlsxConstruct::PivotTable, Outcome::Carried);
        }
    }
    if number > 0 {
        out.close("table:data-pilot-tables");
    }
    out.into_text()
}

/// The cells of the table with the filters over it, which Calc counts in.
fn with_filters(pivot: &FilePivot, groups: &Groups) -> Option<CellRange> {
    let filters = groups.labels.len() - pivot.rows.len() - pivot.across.len();
    let (first, last) = (pivot.shown.first(), pivot.shown.last());
    if filters == 0 {
        return Some(pivot.shown);
    }
    // One blank line stands between the two.
    let top = first.row.to_usize().checked_sub(filters + 1)?;
    let top = CellRef {
        row: Pos::from_usize(top),
        col: first.col,
    };
    Some(CellRange::spanning(top, last))
}

fn table_xml(
    out: &mut XmlWriter,
    pivot: &FilePivot,
    groups: &Groups,
    (number, shown, source): (usize, &str, &str),
) {
    out.open(
        "table:data-pilot-table",
        &[
            ("table:name", &format!("DataPilot{number}")),
            ("table:application-data", ""),
            ("table:target-range-address", shown),
            ("table:show-filter-button", "false"),
            (
                "table:grand-total",
                match pivot.totals {
                    PivotTotals::Shown => "both",
                    PivotTotals::Hidden => "none",
                },
            ),
        ],
    );
    out.empty(
        "table:source-cell-range",
        &[("table:cell-range-address", source)],
    );
    let title = |column: Pos<PivotCol>| {
        let title = groups.titles.get(column.to_usize());
        title.map_or("", String::as_str)
    };
    for (at, field) in pivot.rows.iter().enumerate() {
        let outer = at + 1 < pivot.rows.len();
        let side = match pivot.totals {
            PivotTotals::Shown if outer => FieldSide::RowWithSubtotal,
            PivotTotals::Shown | PivotTotals::Hidden => FieldSide::Row,
        };
        let labels = groups.of_column(field.column);
        field_xml(out, title(field.column), side, labels);
    }
    for field in &pivot.across {
        let labels = groups.of_column(field.column);
        field_xml(out, title(field.column), FieldSide::Column, labels);
    }
    for labels in &groups.labels {
        let mut fields = pivot.rows.iter().chain(&pivot.across);
        if fields.all(|field| field.column != labels.column) {
            field_xml(out, title(labels.column), FieldSide::Page, Some(labels));
        }
    }
    for value in &pivot.values {
        out.open(
            "table:data-pilot-field",
            &[
                ("table:source-field-name", title(value.column)),
                ("tableooo:display-name", &value.title),
                ("table:orientation", "data"),
                (
                    "table:function",
                    match value.figure {
                        FileFigure::Sum => "sum",
                        FileFigure::Count => "count",
                        FileFigure::Average => "average",
                        FileFigure::Smallest => "min",
                        FileFigure::Largest => "max",
                    },
                ),
            ],
        );
        if value.share == Shares::OfTotal {
            out.empty(
                "table:data-pilot-field-reference",
                &[
                    ("table:field-name", ""),
                    ("table:member-type", "named"),
                    ("table:member-name", ""),
                    ("table:type", "total-percentage"),
                ],
            );
        }
        out.close("table:data-pilot-field");
    }
    out.close("table:data-pilot-table");
}

/// Where a field that groups or filters stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldSide {
    Row,
    /// A row field over inner ones, with the subtotal of each group.
    RowWithSubtotal,
    Column,
    /// A filter on a column that groups nothing.
    Page,
}

fn field_xml(out: &mut XmlWriter, title: &str, side: FieldSide, labels: Option<&Labels>) {
    let orientation = match side {
        FieldSide::Row | FieldSide::RowWithSubtotal => "row",
        FieldSide::Column => "column",
        FieldSide::Page => "page",
    };
    out.open(
        "table:data-pilot-field",
        &[
            ("table:source-field-name", title),
            ("table:orientation", orientation),
            ("table:function", "auto"),
        ],
    );
    out.open("table:data-pilot-level", &[("table:show-empty", "false")]);
    if side == FieldSide::RowWithSubtotal {
        out.open("table:data-pilot-subtotals", &[]);
        out.empty("table:data-pilot-subtotal", &[("table:function", "auto")]);
        out.close("table:data-pilot-subtotals");
    }
    if let Some(labels) = labels {
        let left_out = labels.list.iter().filter(|one| one.kept == Kept::LeftOut);
        let mut members = left_out.peekable();
        if members.peek().is_some() {
            out.open("table:data-pilot-members", &[]);
            for member in members {
                out.empty(
                    "table:data-pilot-member",
                    &[
                        ("table:name", &spelled(&member.label)),
                        ("table:display", "false"),
                        ("table:show-details", "true"),
                    ],
                );
            }
            out.close("table:data-pilot-members");
        }
        out.empty(
            "table:data-pilot-sort-info",
            &[
                (
                    "table:order",
                    match labels.order {
                        LabelOrder::Ascending => "ascending",
                        LabelOrder::Descending => "descending",
                    },
                ),
                ("table:sort-mode", "name"),
            ],
        );
    }
    if orientation == "row" {
        out.empty(
            "table:data-pilot-layout-info",
            &[
                ("table:layout-mode", "outline-subtotals-top"),
                ("table:add-empty-lines", "false"),
            ],
        );
    }
    out.close("table:data-pilot-level");
    out.close("table:data-pilot-field");
}

/// The name of a label. The format has no other mark of what it holds.
fn spelled(label: &PivotLabel) -> String {
    match label {
        PivotLabel::Number(n) => n.to_string(),
        PivotLabel::Text(text) | PivotLabel::Error(text) => text.clone(),
        PivotLabel::Boolean(b) => if *b { "TRUE" } else { "FALSE" }.to_owned(),
        PivotLabel::Empty => String::new(),
    }
}

/// Put each table of `pilots` on its sheet. Answers how many use what Ambre
/// lacks.
pub(super) fn read_pilots(pilots: &[Node], sheets: &mut [Sheet]) -> Count<Occurrences> {
    let mut unfollowed = 0;
    for pilot in pilots {
        let read = read_table(pilot, |name, range| titles_of(sheets, name, range));
        let on = read.and_then(|(name, pivot)| {
            let sheet = sheets.iter_mut().find(|sheet| sheet.name.as_str() == name);
            Some((sheet?, pivot))
        });
        match on {
            Some((sheet, pivot)) => sheet.pivots.push(pivot),
            None => unfollowed += 1,
        }
    }
    Count::of(unfollowed)
}

/// The first row of `range`, which names the fields. A cell with no text names
/// none.
fn titles_of(sheets: &[Sheet], name: &str, range: CellRange) -> Option<Vec<String>> {
    let sheet = sheets.iter().find(|sheet| sheet.name.as_str() == name)?;
    let (first, last) = (range.first(), range.last());
    let columns = last.col.to_usize() - first.col.to_usize() + 1;
    let mut titles = vec![String::new(); columns];
    for cell in &sheet.cells {
        if cell.at.row != first.row || !range.contains(cell.at) {
            continue;
        }
        let title = match &cell.content {
            Content::Value(value) => value,
            Content::Formula { cached, .. } | Content::TrameFormula { cached, .. } => cached,
        };
        let place = cell.at.col.to_usize() - first.col.to_usize();
        if let Some(held) = titles.get_mut(place) {
            *held = match title {
                Value::Text(text) => text.clone(),
                Value::Number(n) => n.to_string(),
                _ => continue,
            };
        }
    }
    Some(titles)
}

/// The table `node` holds, and the name of its sheet. `titles` gives the first row of a range of a sheet,
/// which names the fields. `None` when Ambre lacks what the table uses.
fn read_table(
    node: &Node,
    titles: impl Fn(&str, CellRange) -> Option<Vec<String>>,
) -> Option<(String, FilePivot)> {
    let (sheet, shown) = place(node.attr("target-range-address")?)?;
    // The button over the table takes a line, and it shows when nothing says.
    let mut filters = usize::from(node.attr("show-filter-button") != Some("false"));
    let cells = node.child("source-cell-range")?;
    if cells
        .child("filter")
        .is_some_and(|filter| !filter.children().is_empty())
    {
        return None;
    }
    let (from, range) = place(cells.attr("cell-range-address")?)?;
    let titles = titles(&from, range)?;
    let column_of = |field: &Node| -> Option<Pos<PivotCol>> {
        let name = field.attr("source-field-name")?;
        titles
            .iter()
            .position(|title| title == name)
            .map(Pos::from_usize)
    };
    let mut pivot = FilePivot {
        shown,
        source: FileSource {
            sheet: from,
            range,
            counted: range,
            grown: Grown::No,
        },
        rows: Vec::new(),
        across: Vec::new(),
        values: Vec::new(),
        left_out: Vec::new(),
        totals: match node.attr("grand-total") {
            Some("none") => PivotTotals::Hidden,
            _ => PivotTotals::Shown,
        },
        origin: PivotOrigin::Elsewhere,
        styled: Vec::new(),
    };
    let fields = node.children().iter();
    for field in fields.filter(|child| child.name() == "data-pilot-field") {
        if field.attr("is-data-layout-field") == Some("true") {
            continue;
        }
        let orientation = field.attr("orientation")?;
        if orientation == "hidden" {
            continue;
        }
        let column = column_of(field)?;
        if orientation == "data" {
            pivot.values.push(value_of(field, column)?);
            continue;
        }
        let level = field.child("data-pilot-level");
        let sorted = level.and_then(|level| level.child("data-pilot-sort-info"));
        if field.child("data-pilot-groups").is_some()
            || sorted.is_some_and(|sorted| sorted.attr("sort-mode") == Some("data"))
        {
            return None;
        }
        let one = PivotField {
            column,
            part: PivotPart::Whole,
            order: match sorted.and_then(|sorted| sorted.attr("order")) {
                Some("descending") => LabelOrder::Descending,
                _ => LabelOrder::Ascending,
            },
        };
        match orientation {
            "row" => pivot.rows.push(one),
            "column" => pivot.across.push(one),
            "page" => filters += 1,
            _ => return None,
        }
        let members = level.and_then(|level| level.child("data-pilot-members"));
        let members = members.map(Node::children).unwrap_or_default();
        // A filter on one page alone shows no other member. Its mark to ignore
        // that page hands the filter back to the members.
        let page = field
            .attr("selected-page")
            .filter(|_| field.attr("ignore-selected-page") != Some("true"));
        if page.is_some() && members.is_empty() {
            return None;
        }
        let is_out = |member: &&Node| match page {
            Some(page) => member.attr("name") != Some(page),
            None => member.attr("display") == Some("false"),
        };
        pivot.left_out.extend(
            members
                .iter()
                .filter(is_out)
                .map(|member| (column, label_of(member.attr("name").unwrap_or_default()))),
        );
    }
    pivot.shown = under_filters(shown, filters)?;
    Some((sheet, pivot))
}

/// The cells of the table alone: `filters` lines and a blank one stand over it.
fn under_filters(range: CellRange, filters: usize) -> Option<CellRange> {
    if filters == 0 {
        return Some(range);
    }
    let first = CellRef {
        row: Pos::from_usize(range.first().row.to_usize() + filters + 1),
        col: range.first().col,
    };
    (first.row <= range.last().row).then(|| CellRange::spanning(first, range.last()))
}

/// What a name says of its label. The workbook then says whether the figures
/// come out the same.
fn label_of(name: &str) -> PivotLabel {
    match name {
        "" => PivotLabel::Empty,
        "TRUE" => PivotLabel::Boolean(true),
        "FALSE" => PivotLabel::Boolean(false),
        _ => match name.parse::<f64>() {
            Ok(n) if n.is_finite() => PivotLabel::Number(n),
            _ => PivotLabel::Text(name.to_owned()),
        },
    }
}

fn value_of(field: &Node, column: Pos<PivotCol>) -> Option<PivotValue> {
    let share = match field.child("data-pilot-field-reference") {
        None => Shares::Off,
        Some(reference) => match reference.attr("type")? {
            "none" => Shares::Off,
            "total-percentage" => Shares::OfTotal,
            _ => return None,
        },
    };
    Some(PivotValue {
        column,
        figure: match field.attr("function").unwrap_or("auto") {
            "auto" | "sum" => FileFigure::Sum,
            "count" => FileFigure::Count,
            "average" => FileFigure::Average,
            "min" => FileFigure::Smallest,
            "max" => FileFigure::Largest,
            _ => return None,
        },
        share,
        title: field.attr("display-name").unwrap_or_default().to_owned(),
    })
}

/// The sheet and the cells an address names.
fn place(cited: &str) -> Option<(String, CellRange)> {
    let excel = excel_range(cited)?;
    let (sheet, range) = excel.rsplit_once('!')?;
    let sheet = match sheet
        .strip_prefix('\'')
        .and_then(|name| name.strip_suffix('\''))
    {
        Some(quoted) => quoted.replace("''", "'"),
        None => sheet.to_owned(),
    };
    Some((sheet, CellRange::parse(range)?))
}

/// The tests of the Calc form.
#[cfg(test)]
#[path = "pivot_tests.rs"]
mod tests;
