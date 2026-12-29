//! The part of Ambre: the settings of each pivot table of the workbook, as the
//! document holds them. Both formats carry the same part. A program that does
//! not know it drops it, and the settings it could not follow with it.

use ambre_core::Payload;
use ambre_core::index::Pos;

use super::model::{
    Added, FileFigure, FilePivot, FileSource, Grown, LabelOrder, OwnStyle, PivotField, PivotLabel,
    PivotOrigin, PivotPart, PivotTotals, PivotValue, Shares,
};
use crate::cellref::{CellRange, CellRef};
use crate::model::Workbook;
use crate::opc::{PartBytes, RelKind, XmlWriter};
use crate::xml::{self, Element, XmlError};

/// The name of the part in the package.
pub(crate) const OWN_PART: &str = "ambre/pivots.xml";

/// The media type of the part.
pub(crate) const OWN_TYPE: &str = "application/vnd.ambre.pivots+xml";

/// The relationship of the workbook part to it.
pub(crate) const OWN_REL: RelKind = RelKind::new(OWN_KIND);

/// The type of that relationship.
pub(crate) const OWN_KIND: &str = "urn:ambre:spreadsheet:1.0:pivots";

const NAMESPACE: &str = "urn:ambre:spreadsheet:1.0";

/// A setting the part spells with one word.
trait Word: Copy + PartialEq + 'static {
    const WORDS: &'static [(Self, &'static str)];

    fn word(self) -> &'static str {
        let mut words = Self::WORDS.iter();
        words
            .find(|(one, _)| *one == self)
            .map_or("", |(_, word)| word)
    }

    /// The setting the attribute `name` of `from` spells. `None` for a word a
    /// later build writes.
    fn read(from: &Element, name: &str) -> Option<Self> {
        let held = from.attr(name)?;
        let mut words = Self::WORDS.iter();
        words.find(|(_, word)| *word == held).map(|(one, _)| *one)
    }
}

impl Word for Grown {
    const WORDS: &'static [(Self, &'static str)] = &[(Self::No, "no"), (Self::Under, "under")];
}

impl Word for PivotPart {
    const WORDS: &'static [(Self, &'static str)] = &[
        (Self::Whole, "whole"),
        (Self::Year, "year"),
        (Self::Quarter, "quarter"),
        (Self::Month, "month"),
        (Self::Day, "day"),
    ];
}

impl Word for LabelOrder {
    const WORDS: &'static [(Self, &'static str)] =
        &[(Self::Ascending, "up"), (Self::Descending, "down")];
}

impl Word for FileFigure {
    const WORDS: &'static [(Self, &'static str)] = &[
        (Self::Sum, "sum"),
        (Self::Count, "count"),
        (Self::Average, "average"),
        (Self::Smallest, "smallest"),
        (Self::Largest, "largest"),
    ];
}

impl Word for Shares {
    const WORDS: &'static [(Self, &'static str)] = &[(Self::Off, "off"), (Self::OfTotal, "total")];
}

impl Word for PivotTotals {
    const WORDS: &'static [(Self, &'static str)] =
        &[(Self::Shown, "shown"), (Self::Hidden, "hidden")];
}

impl Word for Added {
    const WORDS: &'static [(Self, &'static str)] = &[
        (Self::Bold, "bold"),
        (Self::Fill, "fill"),
        (Self::Format, "format"),
        (Self::Align, "align"),
        (Self::Wrap, "wrap"),
        (Self::Line, "line"),
    ];
}

/// The part of `workbook`, `None` when it holds no pivot table.
pub(crate) fn own_part(workbook: &Workbook) -> Option<Payload<PartBytes>> {
    if workbook.sheets.iter().all(|sheet| sheet.pivots.is_empty()) {
        return None;
    }
    let mut out = XmlWriter::new();
    out.open("pivots", &[("xmlns", NAMESPACE)]);
    for sheet in &workbook.sheets {
        for pivot in &sheet.pivots {
            write_table(&mut out, sheet.name.as_str(), pivot);
        }
    }
    out.close("pivots");
    Some(out.finish())
}

fn write_table(out: &mut XmlWriter, sheet: &str, pivot: &FilePivot) {
    out.open(
        "pivot",
        &[
            ("sheet", sheet),
            ("shown", &pivot.shown.to_string()),
            ("from", &pivot.source.sheet),
            ("range", &pivot.source.range.to_string()),
            ("grows", pivot.source.grown.word()),
            ("totals", pivot.totals.word()),
        ],
    );
    for (tag, fields) in [("row", &pivot.rows), ("column", &pivot.across)] {
        for field in fields {
            out.empty(
                tag,
                &[
                    ("of", &field.column.get().to_string()),
                    ("part", field.part.word()),
                    ("order", field.order.word()),
                ],
            );
        }
    }
    for value in &pivot.values {
        out.empty(
            "value",
            &[
                ("of", &value.column.get().to_string()),
                ("figure", value.figure.word()),
                ("share", value.share.word()),
                ("title", &value.title),
            ],
        );
    }
    for (column, label) in &pivot.left_out {
        let (holds, text) = match label {
            PivotLabel::Number(n) => ("number", n.to_string()),
            PivotLabel::Text(text) => ("text", text.clone()),
            PivotLabel::Boolean(b) => ("boolean", b.to_string()),
            PivotLabel::Error(error) => ("error", error.clone()),
            PivotLabel::Empty => ("empty", String::new()),
        };
        out.empty(
            "without",
            &[
                ("of", &column.get().to_string()),
                ("holds", holds),
                ("label", &text),
            ],
        );
    }
    for cell in &pivot.styled {
        let added: Vec<&str> = cell.added.iter().map(|added| added.word()).collect();
        out.empty(
            "styled",
            &[("at", &cell.at.to_string()), ("added", &added.join(" "))],
        );
    }
    out.close("pivot");
}

/// The tables of the part `bytes`, each with the name of its sheet. `None`
/// for one this build cannot read whole: its figures stay in the cells.
///
/// # Errors
///
/// A part that is no XML.
pub(crate) fn read_own(bytes: &[u8]) -> Result<Vec<Option<(String, FilePivot)>>, XmlError> {
    let root = xml::parse_tree(bytes)?;
    let tables = root.children("pivot");
    Ok(tables
        .map(|table| Some((table.attr("sheet")?.to_owned(), read_table(table)?)))
        .collect())
}

fn read_table(table: &Element) -> Option<FilePivot> {
    let range = CellRange::parse(table.attr("range")?)?;
    let fields = |tag| -> Option<Vec<PivotField>> {
        table
            .children(tag)
            .map(|field| {
                Some(PivotField {
                    column: column_of(field)?,
                    part: PivotPart::read(field, "part")?,
                    order: LabelOrder::read(field, "order")?,
                })
            })
            .collect()
    };
    let values = table.children("value").map(|value| {
        Some(PivotValue {
            column: column_of(value)?,
            figure: FileFigure::read(value, "figure")?,
            share: Shares::read(value, "share")?,
            title: value.attr("title").unwrap_or_default().to_owned(),
        })
    });
    let labels = table
        .children("without")
        .map(|label| Some((column_of(label)?, label_of(label)?)));
    let styled = table.children("styled").map(|cell| {
        let added = cell.attr("added")?.split(' ');
        Some(OwnStyle {
            at: CellRef::parse(cell.attr("at")?)?,
            added: added
                .filter_map(|word| Added::WORDS.iter().find(|(_, held)| *held == word))
                .map(|(added, _)| *added)
                .collect(),
        })
    });
    Some(FilePivot {
        shown: CellRange::parse(table.attr("shown")?)?,
        source: FileSource {
            sheet: table.attr("from")?.to_owned(),
            range,
            counted: range,
            grown: Grown::read(table, "grows")?,
        },
        rows: fields("row")?,
        across: fields("column")?,
        values: values.collect::<Option<_>>()?,
        left_out: labels.collect::<Option<_>>()?,
        totals: PivotTotals::read(table, "totals")?,
        origin: PivotOrigin::Ambre,
        styled: styled.collect::<Option<_>>()?,
    })
}

fn column_of(from: &Element) -> Option<Pos<super::PivotCol>> {
    from.attr("of")?.parse().ok().map(Pos::new)
}

fn label_of(from: &Element) -> Option<PivotLabel> {
    let text = from.attr("label")?;
    Some(match from.attr("holds")? {
        "number" => PivotLabel::Number(text.parse().ok()?),
        "text" => PivotLabel::Text(text.to_owned()),
        "boolean" => PivotLabel::Boolean(text.parse().ok()?),
        "error" => PivotLabel::Error(text.to_owned()),
        "empty" => PivotLabel::Empty,
        _ => return None,
    })
}
