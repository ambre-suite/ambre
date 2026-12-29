use super::*;
use crate::message::{CellFormat, PatternRefusal, StylePatch, TrameCommand, TrameRefusal};
use crate::{CellPos, Col, Row};
use ambre_core::index::Pos;

const A1: CellPos = CellPos {
    row: Pos::<Row>::new(0),
    col: Pos::<Col>::new(0),
};

/// A sheet whose active cell, A1, holds `text`.
fn over(text: &str) -> TrameState {
    let mut state = TrameState::new();
    if !text.is_empty() {
        state.enter_text(A1.row, A1.col, text.to_owned());
    }
    state
}

fn tried(state: &mut TrameState, pattern: &str) -> PatternShown {
    let told = state.handle_command(TrameCommand::TryPattern {
        pattern: Redacted::new(pattern.to_owned()),
    });
    assert!(told.update.is_none(), "a try writes nothing");
    match &told.display[..] {
        [TrameEvent::PatternTried(answer)] => {
            assert_eq!(answer.pattern.as_str(), pattern);
            assert_eq!(answer.at, A1);
            answer.shown.clone()
        }
        other => panic!("one answer expected: {other:?}"),
    }
}

/// `TRAME-426`: a try answers what the active cell would show, and leaves the
/// cell as it is.
#[test]
fn a_try_answers_what_the_cell_would_show() {
    let number = |text: &str| PatternShown::Number(Redacted::new(text.to_owned()));
    let mut state = over("-1234.5");
    for (pattern, shown) in [
        ("#,##0.00", "-1,234.50"),
        ("#,##0;(#,##0)", "(1,235)"),
        ("0\" kg\"", "-1235 kg"),
    ] {
        assert_eq!(tried(&mut state, pattern), number(shown), "{pattern}");
    }
    assert_eq!(state.displayed_text(A1, &state.shown_forms()), "-1234.5");
    let word = PatternShown::Word(Redacted::new("n/a".to_owned()));
    assert_eq!(tried(&mut over("n/a"), "0.0"), word);
    assert_eq!(tried(&mut over(""), "0.0"), PatternShown::Nothing);
    assert_eq!(
        tried(&mut over("n/a"), "0 \"kg"),
        PatternShown::Refused(PatternRefusal::OpenQuote)
    );
}

/// `TRAME-427`: a pattern that does not read is refused whole, and the cell
/// keeps its format.
#[test]
fn an_unreadable_pattern_formats_nothing() {
    let mut state = over("5");
    let mut give = |pattern: &str| {
        state.handle_command(TrameCommand::SetCellStyle {
            patch: StylePatch {
                format: Some(CellFormat::Custom(pattern.to_owned())),
                ..Default::default()
            },
        })
    };
    assert!(give("0.0").update.is_some());
    let told = give("kg");
    assert!(told.update.is_none());
    assert!(matches!(
        &told.display[..],
        [TrameEvent::Error {
            refusal: TrameRefusal::PatternUnreadable
        }]
    ));
    assert_eq!(state.displayed_text(A1, &state.shown_forms()), "5.0");
}

/// `TRAME-436`: in a French workbook, `# ##0,00` groups the thousands and
/// shows two places. Read in the stored marks, it shows something else.
#[test]
fn a_pattern_typed_in_french_reads_as_it_is_written() {
    let mut state = over("1234.5");
    let french = ambre_client_core::DocumentLocale::parse("fr").expect("a language");
    let marks = crate::message::PatternMarks::of(&french.forms());
    state.handle_command(TrameCommand::SetDocumentLocale { locale: french });
    let shown = PatternShown::Number(Redacted::new("1\u{202f}234,50".to_owned()));
    assert_eq!(tried(&mut state, &marks.stored("# ##0,00")), shown);
    assert_ne!(tried(&mut state, "# ##0,00"), shown);
}
