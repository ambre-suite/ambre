use super::*;
use crate::message::PatternRefusal;

fn typing(text: &str) -> State {
    let mut state = State::default();
    state.update(Msg::Typed(text.to_owned()));
    state
}

fn answer(pattern: &str, shown: PatternShown) -> Msg {
    Msg::Tried(PatternTry {
        pattern: Redacted::new(pattern.to_owned()),
        at: CellPos::default(),
        shown,
    })
}

/// The format `command` gives, if it gives one.
fn given(command: Option<TrameCommand>) -> Option<CellFormat> {
    match command {
        Some(TrameCommand::SetCellStyle { patch }) => patch.format,
        _ => None,
    }
}

fn custom(pattern: &str) -> CellFormat {
    CellFormat::Custom(pattern.to_owned())
}

/// `TRAME-UI-330`: each key asks what the cell would show, a blank field asks
/// nothing, and an answer to an older text is not shown.
#[test]
fn a_key_asks_for_its_result_and_writes_nothing() {
    let mut state = State::default();
    assert!(state.update(Msg::Typed("  ".to_owned())).is_none());
    let asked = state.update(Msg::Typed("0.0".to_owned()));
    assert!(matches!(
        asked,
        Some(TrameCommand::TryPattern { pattern }) if pattern.as_str() == "0.0"
    ));
    let shown = PatternShown::Number(Redacted::new("5".to_owned()));
    state.update(answer("0", shown.clone()));
    assert_eq!(state.result(), None, "the answer to an older text");
    state.update(answer("0.0", shown.clone()));
    assert_eq!(state.result(), Some((CellPos::default(), &shown)));
}

/// `TRAME-UI-385`: the form waits behind the last row of the format list. It
/// shows over a cell that holds a pattern, and while a text is not applied.
#[test]
fn the_form_waits_behind_the_last_row_of_the_list() {
    let mut state = State::default();
    state.update(Msg::CellShown(CellFormat::General));
    assert_eq!(state.shows(), OwnForm::Away);
    assert!(state.update(Msg::OwnPicked).is_none(), "nothing is written");
    assert_eq!(state.shows(), OwnForm::Shown);
    // The next cell has a family of its own.
    state.update(Msg::CellShown(CellFormat::Percent));
    assert_eq!(state.shows(), OwnForm::Away);
    state.update(Msg::CellShown(custom("0.0")));
    assert_eq!(state.shows(), OwnForm::Shown);
    // A text the user wrote outlives a move (`CHROME-695`), and gives way to
    // the family they choose.
    state.update(Msg::Typed("0.00".to_owned()));
    state.update(Msg::CellShown(CellFormat::General));
    assert_eq!(state.shows(), OwnForm::Shown);
    let given = given(state.update(Msg::FamilyPicked(CellFormat::Percent)));
    assert_eq!(given, Some(CellFormat::Percent));
    assert_eq!(state.shows(), OwnForm::Away);
}

/// `TRAME-UI-331`: Apply writes a pattern that reads, and nothing for a blank
/// or a refused one.
#[test]
fn apply_writes_a_pattern_that_reads() {
    let mut state = typing("0.0");
    assert_eq!(given(state.update(Msg::ApplyPressed)), Some(custom("0.0")));
    assert!(typing(" ").update(Msg::ApplyPressed).is_none());
    let mut state = typing("kg");
    state.update(answer("kg", PatternShown::Refused(PatternRefusal::NoPlace)));
    assert!(state.update(Msg::ApplyPressed).is_none());
    assert_eq!(state.pattern(), "kg", "the text stays to be corrected");
}

/// `CHROME-695`: the field shows the pattern of the cell. What the user writes
/// stays when the cell takes another format or another cell is chosen.
#[test]
fn what_the_user_writes_stays_until_the_cell_has_it() {
    let mut state = State::default();
    state.update(Msg::CellShown(custom("0.0")));
    assert_eq!(state.pattern(), "0.0");
    state.update(Msg::Typed("0.00".to_owned()));
    state.update(Msg::CellShown(CellFormat::Percent));
    assert_eq!(state.pattern(), "0.00");
    state.update(Msg::ApplyPressed);
    state.update(Msg::CellShown(custom("0.00")));
    state.update(Msg::CellShown(CellFormat::General));
    assert_eq!(state.pattern(), "", "applied, then undone");
}

/// `TRAME-UI-331`: General clears the format and the field.
#[test]
fn general_clears_the_format_and_the_field() {
    let mut state = typing("0.0");
    let sent = state.update(Msg::GeneralPressed);
    assert_eq!(given(sent), Some(CellFormat::General));
    assert_eq!(state.pattern(), "");
}

/// `TRAME-436`: the field shows and takes the marks of the document, and the
/// commands carry the stored form.
#[test]
fn the_field_takes_the_marks_of_the_document() {
    let french = ambre_client_core::DocumentLocale::parse("fr").expect("a language");
    let marks = PatternMarks::of(&french.forms());
    let mut state = State::default();
    state.update(Msg::MarksShown(marks));
    state.update(Msg::CellShown(custom("0.0%")));
    assert_eq!(state.pattern(), "0,0%");
    let asked = state.update(Msg::Typed("# ##0,00".to_owned()));
    assert!(matches!(
        asked,
        Some(TrameCommand::TryPattern { pattern }) if pattern.as_str() == "#,##0.00"
    ));
    let shown = PatternShown::Number(Redacted::new("5,00".to_owned()));
    state.update(answer("#,##0.00", shown.clone()));
    assert_eq!(state.result(), Some((CellPos::default(), &shown)));
    assert_eq!(
        given(state.update(Msg::ApplyPressed)),
        Some(custom("#,##0.00"))
    );
    state.update(Msg::ReadyPressed(READY[0]));
    assert_eq!(state.pattern(), "#\u{202f}##0,00");
}
