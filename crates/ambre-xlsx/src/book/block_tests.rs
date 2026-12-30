//! The ranges of a file as one block, and the nearest block to the ranges
//! that share none.

use ambre_chart::{CitedRange, FileCells, FileChart, FileSeries};
use ambre_core::Validated;

use super::*;
use crate::model::SheetName;

fn sheet(name: &str) -> Sheet {
    Sheet::named(Validated::<SheetName>::parse(name.to_owned()).expect("a name"))
}

fn workbook() -> Workbook {
    Workbook {
        sheets: vec![sheet("Data"), sheet("O'Hara 1")],
        styles: vec![crate::model::CellStyle::default()],
        media: ambre_core::index::IdxVec::new(),
    }
}

fn cells(range: &str) -> FileCells {
    FileCells {
        range: (!range.is_empty()).then(|| Validated::<CitedRange>::new(range)),
        cells: Vec::new(),
    }
}

/// A chart of series given as their name, their labels and their values.
fn chart(series: &[[&str; 3]]) -> FileChart {
    let of = |[name, across, values]: &[&str; 3]| FileSeries {
        name: cells(name),
        across: cells(across),
        values: cells(values),
        look: SeriesLook::default(),
    };
    FileChart {
        series: series.iter().map(of).collect(),
        ..FileChart::default()
    }
}

/// The block of `series` as its range, the first cell of each series, and
/// how it fits.
fn read(series: &[[&str; 3]]) -> Option<(String, Vec<String>, Fit)> {
    let (block, series, fit) = block_of(&chart(series), &workbook())?;
    let range = format!(
        "{}!{}:{}",
        block.sheet,
        block.range.first(),
        block.range.last()
    );
    let first = series.iter().map(|one| one.first.to_string()).collect();
    Some((range, first, fit))
}

fn found(range: &str, first: &[&str], fit: Fit) -> Option<(String, Vec<String>, Fit)> {
    let first = first.iter().map(|&at| at.to_owned()).collect();
    Some((range.to_owned(), first, fit))
}

/// `CHART-029`: names, labels and values side by side are one block, whatever
/// the order of the series and the lines between them.
#[test]
fn ranges_side_by_side_are_one_block() {
    let columns = [
        ["Data!$D$1", "Data!$A$2:$A$9", "Data!$D$2:$D$9"],
        ["Data!$B$1", "Data!$A$2:$A$9", "Data!$B$2:$B$9"],
    ];
    assert_eq!(
        read(&columns),
        found("Data!A1:D9", &["D2", "B2"], Fit::Whole)
    );
    let rows = [
        ["'O''Hara 1'!$A$3", "", "'O''Hara 1'!$B$3:$F$3"],
        ["'O''Hara 1'!$A$4", "", "'o''hara 1'!$B$4:$F$4"],
    ];
    assert_eq!(
        read(&rows),
        found("O'Hara 1!A3:F4", &["B3", "B4"], Fit::Whole)
    );
    let bare = [["", "", "Data!$C$5:$C$8"]];
    assert_eq!(read(&bare), found("Data!C5:C8", &["C5"], Fit::Whole));
    // One value per series: the places of the series say what they are.
    let single = [
        ["Data!$A$2", "", "Data!$B$2"],
        ["Data!$A$3", "", "Data!$B$3"],
    ];
    assert_eq!(
        read(&single),
        found("Data!A2:B3", &["B2", "B3"], Fit::Whole)
    );
}

/// `CHART-055`: ranges that share no block give the block that holds them,
/// and the read says that it is not theirs.
#[test]
fn ranges_apart_give_the_nearest_block() {
    let longer = [["", "", "Data!$B$2:$B$5"], ["", "", "Data!$C$4:$C$9"]];
    assert_eq!(
        read(&longer),
        found("Data!B2:C9", &["B2", "C2"], Fit::Nearest)
    );
    let other_sheet = [
        ["", "", "Data!$B$2:$B$5"],
        ["", "", "'O''Hara 1'!$C$2:$C$5"],
    ];
    assert_eq!(
        read(&other_sheet),
        found("Data!B2:B5", &["B2"], Fit::Nearest)
    );
    let twice = [["", "", "Data!$B$2:$B$5"], ["", "", "Data!$B$2:$B$5"]];
    assert_eq!(read(&twice), found("Data!B2:B5", &["B2"], Fit::Nearest));
    let labels_after = [["", "Data!$F$2:$F$5", "Data!$B$2:$B$5"]];
    assert_eq!(
        read(&labels_after),
        found("Data!B2:B5", &["B2"], Fit::Nearest)
    );
    let own_labels = [
        ["", "Data!$A$2:$A$5", "Data!$C$2:$C$5"],
        ["", "Data!$B$2:$B$5", "Data!$D$2:$D$5"],
    ];
    assert_eq!(
        read(&own_labels),
        found("Data!A2:D5", &["C2", "D2"], Fit::Nearest)
    );
    let named_afar = [["Data!$H$1", "", "Data!$B$2:$B$5"]];
    assert_eq!(
        read(&named_afar),
        found("Data!B2:B5", &["B2"], Fit::Nearest)
    );
    // Trame reads no series past the bound, so the far one stays out.
    let far = [["", "", "Data!$B$2:$B$5"], ["", "", "Data!$ZZ$2:$ZZ$5"]];
    assert_eq!(read(&far), found("Data!B2:B5", &["B2"], Fit::Nearest));
    let several_levels = [["", "Data!$A$2:$B$5", "Data!$C$2:$C$5"]];
    assert_eq!(
        read(&several_levels),
        found("Data!B2:C5", &["C2"], Fit::Whole)
    );
}

/// `CHART-029`: a name, a list of ranges, another workbook and typed values
/// name no cell to follow.
#[test]
fn a_chart_that_cites_no_cell_has_no_block() {
    for values in [
        "",
        "Sales",
        "Data!Sales",
        "(Data!$A$1,Data!$A$3)",
        "[1]Data!$A$1:$A$4",
        "Gone!$A$1:$A$4",
        "Data!#REF!",
        "Data!$A$1:$C$4",
    ] {
        assert_eq!(read(&[["", "", values]]), None, "{values}");
    }
}

/// `CHART-029`: a chart that holds to no cell finds the one under its corner,
/// among columns and rows of any size.
#[test]
fn a_place_on_the_sheet_finds_its_cell() {
    let mut sheet = sheet("Data");
    sheet.column_widths.push(crate::model::ColumnWidth {
        first: Pos::new(1),
        last: Pos::new(1),
        width: ambre_core::Px::new(200.0),
    });
    sheet.row_heights.push(crate::model::RowHeight {
        row: Pos::new(0),
        height: ambre_core::Px::new(50.0),
    });
    let at = |x, y| ambre_core::Point::new(ambre_core::Px::new(x), ambre_core::Px::new(y));
    for (point, cell, inset) in [
        (at(0.0, 0.0), "A1", at(0.0, 0.0)),
        (at(70.0, 49.0), "B1", at(6.0, 49.0)),
        (at(265.0, 50.0), "C2", at(1.0, 0.0)),
    ] {
        let corner = sheet.corner_at(point);
        assert_eq!(corner.cell.to_string(), cell);
        assert_eq!(corner.inset, inset);
        assert_eq!(sheet.place_of(corner), point);
    }
}
