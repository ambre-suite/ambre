use super::*;

/// `CHROME-024`: each kind names itself, and only the spreadsheet says it
/// is a cell. A board or a page announced as a cell is the defect.
#[test]
fn only_the_spreadsheet_names_itself_a_cell() {
    let kinds = [
        ContentKind::Spreadsheet,
        ContentKind::Board,
        ContentKind::Page,
        ContentKind::Conversation,
    ];
    for kind in kinds {
        let says_cell = kind.label().to_lowercase().contains("cell")
            || kind.role_description().contains("cell");
        assert_eq!(says_cell, kind == ContentKind::Spreadsheet, "{kind:?}");
    }
    let mut labels: Vec<_> = kinds.iter().map(|k| k.label()).collect();
    labels.dedup();
    assert_eq!(labels.len(), 4, "no two kinds share a name");
}

/// `CHROME-760`: a caret in the window holds the pipe, and one past an edge
/// leaves the pipe at that edge, with its whole line inside.
#[test]
fn the_pipe_stays_in_the_window() {
    let point = |x: f32, y: f32| Point::new(Px::<View>::new(x), Px::<View>::new(y));
    let spot = |x, y| pipe_spot(point(x, y), Px::<View>::new(20.0), point(800.0, 600.0));
    assert_eq!(spot(40.0, 90.0), point(40.0, 90.0));
    assert_eq!(spot(40.0, 1900.0), point(40.0, 580.0));
    assert_eq!(spot(-5.0, -300.0), point(0.0, 0.0));
    assert_eq!(spot(900.0, 590.0), point(800.0, 580.0));
    // A window lower than the line.
    let low = pipe_spot(point(4.0, 9.0), Px::<View>::new(20.0), point(800.0, 10.0));
    assert_eq!(low, point(4.0, 0.0));
}
