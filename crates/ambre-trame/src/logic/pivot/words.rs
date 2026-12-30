//! What a person reads in a cell of a pivot table.
//!
//! The titles, the names of the months and the word of a total are words of
//! the interface, in the language of the reader. A figure takes the number
//! format of the column it comes from, unless its own cell holds one.

use ambre_bus::{Col, Row};
use ambre_client_core::DocumentLocale;
use ambre_commands::{Locale, TitleWords, fill, words};
use ambre_core::index::{Len, Pos};
use ambre_core::{BorderLine, BorderPen, Bounded, Weight};

use super::label::Label;
use super::settings::{Figure, Measure, Part, Share, SourceCol};
use super::settle::{Indices, Standing, Worked};
use super::spoken::Shown;
use super::table::{Look, PivotCell, TableCol, TableRow};
use super::total::is_empty;
use crate::logic::TrameState;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::types::EngineSheet;
use crate::message::{
    CellFormat, CellGround, CellHAlign, CellPos, CellStyle, Decimals, Month, Wrapping,
};

/// A cell of a pivot table as a person reads it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::logic) struct Face {
    /// The words of the cell. `None` for a cell that shows its value.
    pub(in crate::logic) word: Option<String>,
    /// The style of the cell, with the number format of the source.
    pub(in crate::logic) style: CellStyle,
    pub(in crate::logic) weight: Weight,
    pub(in crate::logic) ground: CellGround,
}

/// The style of the first filled cell of each column of a source.
pub(super) type SourceStyles = Vec<CellStyle>;

impl TrameState {
    /// What the cell of a pivot table at `at` shows over `held`, the style its
    /// own cell stores. `None` where no table stands.
    pub(in crate::logic) fn pivot_face(
        &self,
        sheet: Pos<EngineSheet>,
        at: CellPos,
        held: &CellStyle,
        language: Locale,
    ) -> Option<Face> {
        let (table, row, column) = self.pivot_over(sheet, at)?;
        let shown = table.shown()?;
        let look = shown.table.look(row, column);
        let cell = shown.table.cell(row, column);
        let mut style = held.clone();
        if style.format == CellFormat::General {
            self.dress(table, &cell, &mut style);
        }
        // A name over its figures stands on their side, and one in the corner
        // over the labels.
        let over_figures = matches!(cell, PivotCell::Figure(_)) && column > Pos::ZERO;
        if over_figures && style.h_align == CellHAlign::Auto {
            style.h_align = CellHAlign::Right;
        }
        // A title is longer than the figures under it, so it takes two lines
        // where they take one.
        if look == Look::Header && style.wrap == Wrapping::Overflow {
            style.wrap = Wrapping::Wrap;
        }
        if look == Look::Total && style.borders.top.is_none() {
            style.borders.top = Some(BorderPen {
                line: BorderLine::Solid,
                colour: None,
            });
        }
        Some(Face {
            word: shown.word(&cell, language),
            style,
            weight: match look {
                Look::Body => Weight::Regular,
                Look::Strong | Look::Header | Look::Total => Weight::Bold,
            },
            ground: match look {
                Look::Header => CellGround::Header,
                Look::Body | Look::Strong | Look::Total => CellGround::Sheet,
            },
        })
    }

    /// The titles of the tables of the active sheet that stand on `row` and
    /// may take more than one line.
    pub(in crate::logic) fn pivot_titles(&self, row: Pos<Row>) -> Vec<(CellPos, Face)> {
        let rects = self.pivots.on(ACTIVE_SHEET).filter_map(Worked::covers);
        rects
            .filter(|rect| rect.rows().contains(row))
            .flat_map(|rect| rect.cols())
            .map(|col| CellPos::new(row, col))
            .filter_map(|at| {
                let own = self.styles.get(&at).unwrap_or(&self.style_base);
                let face = self.pivot_face(ACTIVE_SHEET, at, own, self.language)?;
                let wraps = face.ground == CellGround::Header && face.style.wrap == Wrapping::Wrap;
                wraps.then_some((at, face))
            })
            .collect()
    }

    /// The table of `sheet` that covers `at`, and the place of `at` in it.
    fn pivot_over(
        &self,
        sheet: Pos<EngineSheet>,
        at: CellPos,
    ) -> Option<(&Worked, Pos<TableRow>, Pos<TableCol>)> {
        let mut tables = self.pivots.on(sheet);
        let table = tables.find(|table| table.covers().is_some_and(|rect| rect.contains(at)))?;
        let corner = table.asked().corner;
        Some((
            table,
            Pos::new(at.row.len_from(corner.row).get()),
            Pos::new(at.col.len_from(corner.col).get()),
        ))
    }

    /// Whether `at` shows a label of a pivot table: a name, even where it is a
    /// number.
    pub(in crate::logic) fn is_pivot_label(&self, sheet: Pos<EngineSheet>, at: CellPos) -> bool {
        self.pivot_over(sheet, at)
            .and_then(|(table, row, column)| Some((table.shown()?, row, column)))
            .is_some_and(|(shown, row, column)| {
                matches!(shown.table.cell(row, column), PivotCell::Label { .. })
            })
    }

    /// The lines from `at` down that stand over the labels of a pivot table,
    /// and name no column of it.
    pub(in crate::logic) fn over_pivot_labels(
        &self,
        sheet: Pos<EngineSheet>,
        at: CellPos,
    ) -> Len<Row> {
        self.pivot_over(sheet, at)
            .and_then(|(table, row, _)| {
                let over = table.shown()?.table.over_labels();
                Some(over.get().saturating_sub(row.get()))
            })
            .map_or(Len::ZERO, Len::new)
    }

    /// Give `style` the number format `cell` takes from its source.
    fn dress(&self, table: &Worked, cell: &PivotCell, style: &mut CellStyle) {
        let column = match cell {
            PivotCell::Value { measure, .. } if measure.share == Share::OfTotal => {
                style.format = CellFormat::Percent;
                style.decimals = Bounded::<Decimals>::new(1);
                return;
            }
            PivotCell::Value { measure, .. } if measure.figure != Figure::Count => measure.column,
            PivotCell::Label {
                column,
                part: Part::Whole | Part::Day,
                ..
            } => *column,
            _ => return,
        };
        let styles = self.pivots.styles.get(&table.asked().id);
        if let Some(source) = styles.and_then(|styles| styles.get(column.to_usize())) {
            style.format = source.format.clone();
            style.decimals = source.decimals;
            style.grouping = source.grouping;
            style.currency.clone_from(&source.currency);
        }
    }

    /// Whether the empty table at `at` waits for its first column there.
    pub(in crate::logic) fn pivot_waits(&self, sheet: Pos<EngineSheet>, at: CellPos) -> bool {
        self.pivots.on(sheet).any(|table| {
            let asked = table.asked();
            asked.corner == at && table.standing() == Standing::Nowhere && asked.settings.is_empty()
        })
    }

    /// The style of the first filled cell of each column `table` reads.
    pub(super) fn source_styles(&self, table: &Worked, indices: &Indices) -> SourceStyles {
        let Some(source) = table.asked().source else {
            return Vec::new();
        };
        let on = self
            .sheets_by_idx
            .get(source.sheet.to_usize())
            .zip(indices.get(&source.sheet));
        let Some((sheet, index)) = on else {
            return Vec::new();
        };
        let styled = |col: Pos<Col>| {
            let first = source
                .rect
                .rows()
                .into_iter()
                .skip(1)
                .map(|row| CellPos::new(row, col))
                .find(|at| {
                    let value = self.engine.value_at(source.sheet, index, *at);
                    value.is_some_and(|value| !is_empty(&value))
                });
            first
                .and_then(|at| self.stored_style(sheet, index, at))
                .unwrap_or_default()
        };
        source.rect.cols().into_iter().map(styled).collect()
    }
}

impl Shown {
    /// The words `cell` shows in `language`. `None` for one that shows a
    /// value.
    fn word(&self, cell: &PivotCell, language: Locale) -> Option<String> {
        let say = |words: TitleWords| words.pick(&language).into_string();
        match cell {
            PivotCell::Title { column, part } => Some(self.heading(*column, *part, language)),
            PivotCell::Figure(measure) => Some(self.named_figure(*measure, language)),
            PivotCell::Total => Some(say(words!("Total"))),
            PivotCell::Label { label, part, .. } => match (label, part) {
                (Label::Empty, _) => Some(say(words!("(empty)"))),
                (Label::Number(quarter), Part::Quarter) => {
                    Some(fill(&say(words!("Q{quarter}")), &[("quarter", quarter)]))
                }
                (Label::Number(month), Part::Month) => Some(month_name(*month, language)),
                _ => None,
            },
            PivotCell::Blank | PivotCell::Value { .. } => None,
        }
    }

    /// The title of a field, with the part of the dates it groups by.
    fn heading(&self, column: Pos<SourceCol>, part: Part, language: Locale) -> String {
        let title = self.title(column);
        let words = match part {
            Part::Whole => return title.to_owned(),
            Part::Year => words!("{title} by year"),
            Part::Quarter => words!("{title} by quarter"),
            Part::Month => words!("{title} by month"),
            Part::Day => words!("{title} by day"),
        };
        fill(words.pick(&language).as_str(), &[("title", &title)])
    }

    /// The title of a figure: what it works out, and of what column.
    pub(super) fn named_figure(&self, measure: Measure, language: Locale) -> String {
        let title = self.title(measure.column);
        let words = match (measure.figure, measure.share) {
            (Figure::Sum, Share::Off) => words!("Sum of {title}"),
            (Figure::Count, Share::Off) => words!("Count of {title}"),
            (Figure::Average, Share::Off) => words!("Average of {title}"),
            (Figure::Smallest, Share::Off) => words!("Smallest of {title}"),
            (Figure::Largest, Share::Off) => words!("Largest of {title}"),
            (Figure::Sum, Share::OfTotal) => words!("Sum of {title}, share"),
            (Figure::Count, Share::OfTotal) => words!("Count of {title}, share"),
            (Figure::Average, Share::OfTotal) => words!("Average of {title}, share"),
            (Figure::Smallest, Share::OfTotal) => words!("Smallest of {title}, share"),
            (Figure::Largest, Share::OfTotal) => words!("Largest of {title}, share"),
        };
        fill(words.pick(&language).as_str(), &[("title", &title)])
    }
}

/// The name of `month` in `language`. A number that is no month, from a cell
/// that holds no date, stays a number.
fn month_name(month: f64, language: Locale) -> String {
    let tag = match language {
        Locale::En => "en",
        Locale::Fr => "fr",
    };
    let names = DocumentLocale::parse(tag)
        .ok()
        .and_then(|l| l.forms().names());
    let held = Bounded::<Month>::new(month as u8).filter(|held| f64::from(held.get()) == month);
    names.zip(held).map_or_else(
        || month.to_string(),
        |(names, month)| names.month(month).to_owned(),
    )
}

/// The unit tests of the words of a table.
#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
