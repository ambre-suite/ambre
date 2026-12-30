use super::*;

fn text(words: &str) -> FileCell {
    FileCell::Text(Validated::new(words.to_owned()))
}

fn number(value: f64) -> FileCell {
    FileCell::Number(Bounded::new(value).expect("a finite number"))
}

fn series(name: &str, across: &[FileCell], values: &[f64]) -> FileSeries {
    FileSeries {
        name: held(vec![text(name)]),
        across: held(across.to_vec()),
        values: held(values.iter().copied().map(number).collect()),
        ..FileSeries::default()
    }
}

fn landed(kind: ChartKind, series: Vec<FileSeries>) -> (Vec<Vec<FileCell>>, TableRoom) {
    let mut chart = FileChart {
        series,
        ..FileChart::default()
    };
    chart.look.kind = kind;
    let (content, room) = chart_of_file(&chart, &Validated::default());
    (content.cells, room)
}

/// `TOILE-IO-230`. The labels of the first series are the ones a reader
/// draws, and a shorter series ends with empty cells.
#[test]
fn the_series_of_a_file_share_the_labels_of_the_first_one() {
    let labels = [text("North"), text("South")];
    let one = series("2025", &labels, &[3.0, 5.0]);
    let two = series("2026", &[], &[1.0]);
    let (cells, room) = landed(ChartKind::Columns, vec![one, two]);
    assert_eq!(room, TableRoom::Whole);
    assert_eq!(
        cells,
        [
            vec![FileCell::Empty, text("2025"), text("2026")],
            vec![text("North"), number(3.0), number(1.0)],
            vec![text("South"), number(5.0), FileCell::Empty],
        ]
    );
}

/// `TOILE-IO-230`. Two series of a scatter that measure different X keep
/// both, each on rows of its own. X a file left out are the ranks.
#[test]
fn the_series_of_a_scatter_keep_their_own_x() {
    let one = series("A", &[number(0.5), number(2.0)], &[3.0, 5.0]);
    let two = series("B", &[], &[7.0, 8.0]);
    let (cells, _) = landed(ChartKind::Scatter, vec![one, two]);
    let empty = FileCell::Empty;
    assert_eq!(
        cells,
        [
            vec![empty.clone(), text("A"), text("B")],
            vec![number(0.5), number(3.0), empty.clone()],
            vec![number(2.0), number(5.0), empty.clone()],
            vec![number(1.0), empty.clone(), number(7.0)],
            vec![number(2.0), empty, number(8.0)],
        ]
    );
}

/// `TOILE-IO-230`. Values past the bound of the table stay out, and the map
/// learns that some did.
#[test]
fn a_table_stops_at_its_bound() {
    let room = lines_beside(Len::of(2)).to_usize() - 1;
    let full = vec![1.0; room];
    let (cells, whole) = landed(ChartKind::Lines, vec![series("A", &[], &full)]);
    assert_eq!((cells.len(), whole), (room + 1, TableRoom::Whole));
    let more = vec![1.0; room + 1];
    let (cells, cut) = landed(ChartKind::Lines, vec![series("A", &[], &more)]);
    assert_eq!((cells.len(), cut), (room + 1, TableRoom::Cut));
}
