//! Tests of the stored form of a chart, with what no build of today writes.

use ambre_chart::{FileCell, SeriesIn};
use ambre_core::Validated;
use loro::{LoroDoc, LoroValue};

use super::*;

/// The map of a chart with one series, and its record.
fn chart() -> (LoroDoc, Fields<ElementKey>) {
    let doc = LoroDoc::new();
    let em = Fields::<ElementKey>::new(doc.get_map("e"));
    let word = |word: &str| FileCell::Text(Validated::new(word.to_owned()));
    let content = ChartContent {
        cells: vec![
            vec![FileCell::Empty, word("Votes")],
            vec![word("Dark"), FileCell::Number(Bounded::new(14.0).unwrap())],
        ],
        ..ChartContent::default()
    };
    let mut counter = 0;
    ChartMap::create(&em, &content, || {
        counter += 1;
        Ok(Id::from_text(format!("l{counter}")))
    })
    .expect("a chart is written");
    (doc, em)
}

/// A chart at every default stores its values and its lines alone
/// (`CHART-004`).
#[test]
fn a_default_stores_no_key() {
    let (_doc, em) = chart();
    let mut keys: Vec<String> = em.map().keys().map(|key| key.to_string()).collect();
    keys.sort();
    assert_eq!(keys, ["grid_cells", "grid_cols", "grid_rows", "series"]);
    let held = em.get(ElementKey::GridCells).expect("the cells");
    let cells = held.into_container().unwrap().into_map().unwrap();
    assert_eq!(cells.len(), 3, "an empty cell stores no key");
}

/// A list a peer left with one line twice reads each line once.
#[test]
fn a_line_listed_twice_reads_once() {
    let (_doc, em) = chart();
    let map = ChartMap::of(&em).expect("a whole chart");
    let line = ChartRecord::read(&em).columns[1].clone();
    map.add(TableSide::Columns, line.clone()).unwrap();
    assert_eq!(ChartRecord::read(&em).columns.len(), 2);
    map.remove(TableSide::Columns, &line).unwrap();
    assert_eq!(
        ChartRecord::read(&em).columns.len(),
        1,
        "and one removal takes both"
    );
}

/// A value of another build reads as an empty cell, and a word no build writes
/// as the default.
#[test]
fn a_value_no_build_writes_reads_as_the_default() {
    let (_doc, em) = chart();
    let whole = ChartRecord::read(&em);
    let map = ChartMap::of(&em).expect("a whole chart");
    let key = cell_key(&whole.rows[1], &whole.columns[1]);
    for odd in [
        LoroValue::Double(f64::NAN),
        LoroValue::Double(f64::INFINITY),
        LoroValue::Bool(true),
        LoroValue::I64(3),
        LoroValue::String("".into()),
    ] {
        map.cells.insert(&key, odd).unwrap();
        assert_eq!(ChartRecord::read(&em).cells[1][1], FileCell::Empty);
    }
    em.insert(ElementKey::SeriesIn, "diagonals").unwrap();
    em.map().insert("chart_kind", "radar").unwrap();
    em.insert(ElementKey::Solid, vec![0xff_u8]).unwrap();
    map.series.insert("nonsense", 1).unwrap();
    map.series
        .insert(&format!("{}/slot", whole.columns[1].as_str()), -4_i64)
        .unwrap();
    let read = ChartRecord::read(&em);
    assert_eq!(read.series_in, SeriesIn::Columns);
    assert_eq!(read.choices, whole.choices);
    assert_eq!(read.solid, None);
    assert_eq!(read.slots(), [Pos::ZERO]);
}

/// A map with no table, which no build writes, reads as an empty chart and
/// takes no write.
#[test]
fn a_chart_with_no_table_reads_empty() {
    let doc = LoroDoc::new();
    let em = Fields::<ElementKey>::new(doc.get_map("e"));
    let read = ChartRecord::read(&em);
    assert!(read.series().is_empty());
    assert!(read.places().is_zero());
    assert!(ChartMap::of(&em).is_none());
}
