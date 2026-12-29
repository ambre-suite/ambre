//! The frozen readings of a pivot table (`SCHEMA-017`), and the commands that
//! write each of its keys (`SCHEMA-018`).

use ambre_core::crdt::CrdtName;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;

use super::schema_reading::{Stored, cell, ordinal};
use crate::logic::TrameState;
use crate::logic::document::Uid;
use crate::logic::document::schema::PivotKey;
use crate::logic::test_support::{at, rect};
use crate::message::{
    LabelKept, PivotArea, PivotField, PivotLabel, PivotPart, PivotPlace, PivotSource, PivotTotals,
    PivotWrite, SourceGrows,
};
use crate::{TrameCommand, TrameEvent};

/// The reading of one key of a pivot table.
pub(super) fn pivot_reading(
    reader: &TrameState,
    stored: &Stored,
    sheet: &Id<Sheet>,
) -> Option<String> {
    let [id, key, rest @ ..] = stored.keys.as_slice() else {
        return None;
    };
    let (_, record) = reader
        .pivot_records(sheet)
        .into_iter()
        .find(|(held, _)| held.as_str() == id)?;
    let column = |uid: &Uid| Some(ordinal(reader.index.col_pos(uid)?.get()));
    Some(match PivotKey::parse(key)? {
        PivotKey::Source => {
            let source = record.source?;
            let range = source.place(&reader.index)?;
            format!(
                "reads {}:{} of {:?}",
                cell(range.top_left),
                cell(range.bottom_right),
                source.sheet(),
            )
        }
        PivotKey::Grows => format!("grows {:?}", record.grows),
        PivotKey::Corner => {
            let corner = record.corner?;
            let place = corner.cell.place(&reader.index)?.top_left;
            format!("opens at {}, written at {}", cell(place), cell(corner.at))
        }
        PivotKey::Fields => {
            let key = rest.first()?;
            let (name, field) = record.fields.iter().find(|(name, _)| name.key() == *key)?;
            format!(
                "column {} by {:?} in the {:?}, at {}, {:?}",
                column(&name.column)?,
                name.part,
                field.area,
                field.rank,
                field.order
            )
        }
        PivotKey::Values => {
            let id = rest.first()?;
            let (_, value) = record.values.iter().find(|(held, _)| held.as_str() == id)?;
            format!(
                "the {:?} of column {}, share {:?}, at {}",
                value.figure,
                column(&value.column)?,
                value.share,
                value.rank
            )
        }
        PivotKey::Filters => {
            let (uid, label) = rest.first()?.split_once('/')?;
            let uid = Uid::parse(uid)?;
            let held = record.left_out.iter().any(|(column, _)| *column == uid);
            format!("column {} leaves out {label:?}: {held}", column(&uid)?)
        }
        PivotKey::Totals => format!("the totals are {:?}", record.totals),
    })
}

/// Make a pivot table that sets every key, over cells of its own under the
/// scenario of the other keys.
pub(super) fn pivot_of_every_key(state: &mut TrameState) {
    let sheet = state.active_sheet.clone();
    let rows = [["a", "b", "c", "d", "e"], ["x", "1", "2", "3", "4"]];
    for (row, cells) in rows.iter().enumerate() {
        for (col, text) in cells.iter().enumerate() {
            state.enter_text(Pos::from_usize(40 + row), Pos::from_usize(col), *text);
        }
    }
    let made = state.handle_command(TrameCommand::Pivot {
        write: PivotWrite::Make {
            source: PivotSource {
                sheet: sheet.clone(),
                range: rect(40, 0, 41, 4),
                grows: SourceGrows::Under,
            },
            place: PivotPlace::At(sheet, at(50, 0)),
        },
    });
    let table = made.display.into_iter().find_map(|event| match event {
        TrameEvent::Pivots(sheet) => sheet.tables.into_iter().next(),
        _ => None,
    });
    let table = table.expect("a pivot table");
    let id = table.id;
    let mut write = |write| {
        state.handle_command(TrameCommand::Pivot { write });
    };
    let parts = [
        PivotPart::Whole,
        PivotPart::Year,
        PivotPart::Quarter,
        PivotPart::Month,
        PivotPart::Day,
    ];
    for (column, part) in table.columns.iter().zip(parts) {
        write(PivotWrite::AddField {
            id: id.clone(),
            column: column.id.clone(),
            area: PivotArea::Rows,
        });
        write(PivotWrite::PartOf {
            id: id.clone(),
            field: PivotField {
                column: column.id.clone(),
                part: PivotPart::Whole,
            },
            part,
        });
    }
    let first = table.columns[0].id.clone();
    write(PivotWrite::AddValue {
        id: id.clone(),
        column: first.clone(),
    });
    write(PivotWrite::Keep {
        id: id.clone(),
        column: first,
        labels: vec![PivotLabel::Text("y".to_owned())],
        kept: LabelKept::LeftOut,
    });
    write(PivotWrite::Totals {
        id,
        totals: PivotTotals::Hidden,
    });
}
