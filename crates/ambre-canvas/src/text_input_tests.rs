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
