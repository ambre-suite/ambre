use super::*;
use crate::message::FilterViewEntry;

fn id(text: &str) -> Id<FilterView> {
    Id::from_text(text.to_owned())
}

/// The views of `sheet`, by id, each named after it, the first one open.
fn list(sheet: &str, views: &[&str]) -> Msg {
    Msg::Listed(ViewList {
        sheet_id: Some(Id::from_text(sheet.to_owned())),
        views: views
            .iter()
            .map(|v| FilterViewEntry {
                id: id(v),
                name: format!("View {v}"),
                criterion: None,
            })
            .collect(),
        active: views.first().map(|v| id(v)),
        temporary: None,
    })
}

fn over_two() -> State {
    let mut state = State::default();
    state.update(list("s0", &["a", "b"]));
    state
}

/// `TRAME-UI-329`: a view is renamed in its place, and a name left as it was
/// sends nothing.
#[test]
fn a_view_is_renamed_in_its_place() {
    let mut state = over_two();
    state.update(Msg::RenamePressed(id("a")));
    assert_eq!(state.renamed().expect("the field").name, "View a");
    assert_eq!(state.rows().first(), Some(&Row::Rename));
    assert!(state.clone().update(Msg::RenameSaved).is_none());
    state.update(Msg::NameTyped(" Late only ".to_owned()));
    assert!(matches!(
        state.update(Msg::RenameSaved),
        Some(TrameCommand::RenameFilterView { view_id, name })
            if view_id == id("a") && name == "Late only"
    ));
    assert!(state.renamed().is_none());
}

/// `TRAME-UI-329`: a blank name renames nothing and says so.
#[test]
fn a_blank_name_keeps_the_field_open() {
    let mut state = over_two();
    state.update(Msg::RenamePressed(id("b")));
    state.update(Msg::NameTyped("  ".to_owned()));
    assert!(state.update(Msg::RenameSaved).is_none());
    assert_eq!(state.renamed().expect("open").refused, Refused::Blank);
}

/// `CHROME-695`: a view another user deletes takes nothing typed away, and the
/// save says that it is gone. Another sheet closes the field.
#[test]
fn a_deleted_view_keeps_what_the_user_typed() {
    let mut state = over_two();
    state.update(Msg::RenamePressed(id("b")));
    state.update(Msg::NameTyped("Mine".to_owned()));
    state.update(list("s0", &["a"]));
    assert_eq!(state.rows().last(), Some(&Row::Rename));
    assert!(state.update(Msg::RenameSaved).is_none());
    let draft = state.renamed().expect("open");
    assert_eq!(
        (draft.name.as_str(), draft.refused),
        ("Mine", Refused::Gone)
    );
    state.update(list("s1", &[]));
    assert!(state.renamed().is_none());
}

/// `TRAME-UI-241`: a press opens a view, or leaves the one open. A name typed
/// saves what the sheet shows, and the field empties.
#[test]
fn a_press_opens_or_leaves_and_a_name_saves() {
    let mut state = over_two();
    assert!(matches!(
        state.update(Msg::ShowPressed(id("a"))),
        Some(TrameCommand::LeaveFilterView { .. })
    ));
    assert!(matches!(
        state.update(Msg::ShowPressed(id("b"))),
        Some(TrameCommand::ActivateFilterView { .. })
    ));
    assert!(state.update(Msg::NewSaved).is_none());
    state.update(Msg::NewNameTyped("Team".to_owned()));
    assert!(matches!(
        state.update(Msg::NewSaved),
        Some(TrameCommand::SaveFilterView { name, .. }) if name == "Team"
    ));
    assert_eq!(state.new_name(), "");
}
