use super::*;
use ambre_core::{DisplayName, Role, Uuid, Validated};

pub const LEA: Id<User> = Id::<User>::from_uuid(Uuid::from_bytes([1; 16]));
const NOE: Id<User> = Id::<User>::from_uuid(Uuid::from_bytes([2; 16]));
const ZOE: Id<User> = Id::<User>::from_uuid(Uuid::from_bytes([3; 16]));
const TOM: Id<User> = Id::<User>::from_uuid(Uuid::from_bytes([4; 16]));

fn member(user_id: Id<User>, name: &str, role: Role) -> DocumentMember {
    DocumentMember {
        user_id,
        name: Validated::<DisplayName>::parse(name).expect("a name"),
        role,
    }
}

fn sheet(name: &str) -> Option<Id<Sheet>> {
    Some(Id::<Sheet>::from_text(name.to_owned()))
}

fn pid(name: &str) -> Id<Protection> {
    Id::<Protection>::from_text(name.to_owned())
}

fn range(text: &str) -> CellRect {
    typed_range(text).expect("a range")
}

/// Léa protected C2:C8 and lets Noé write; Zoé owns the document and Tom
/// reads it.
fn listed(me: Id<User>) -> SheetProtections {
    SheetProtections {
        me: Some(me),
        entries: vec![ProtectionEntry {
            id: pid("p1"),
            range: range("C2:C8"),
            author: LEA,
            terms: ProtectionTerms {
                allowed: vec![NOE],
                description: "Agreed with the bank".to_owned(),
            },
            hold: if me == NOE {
                ProtectionHold::Writes
            } else {
                ProtectionHold::Edits
            },
        }],
        members: vec![
            member(LEA, "Léa", Role::Editor),
            member(NOE, "Noé", Role::Editor),
            member(ZOE, "Zoé", Role::Owner),
            member(TOM, "Tom", Role::Viewer),
        ]
        .into(),
    }
}

fn over_the_sheet(me: Id<User>) -> State {
    let mut state = State::default();
    state.update(Msg::Listed(sheet("s0"), listed(me)));
    state
}

fn names(state: &State) -> Vec<String> {
    let candidates = state.candidates();
    candidates
        .iter()
        .map(|m| m.name.as_str().to_owned())
        .collect()
}

/// `TRAME-UI-308`: a line names the cells, the reason and who writes.
#[test]
fn a_line_names_the_cells_the_reason_and_who_writes() {
    assert_eq!(
        over_the_sheet(NOE).lines(),
        [Line {
            id: pid("p1"),
            cells: "C2:C8".to_owned(),
            reason: "Agreed with the bank".to_owned(),
            writers: vec!["Léa".to_owned(), "Noé".to_owned()],
            hold: ProtectionHold::Writes,
        }]
    );
}

/// `TRAME-UI-309`: a new protection takes the selection, a reason and the
/// members the user ticks.
#[test]
fn a_new_protection_sends_the_cells_the_reason_and_the_members() {
    let mut state = over_the_sheet(LEA);
    state.update(Msg::AddPressed(range("B2")));
    assert_eq!(names(&state), ["Noé"]);
    state.update(Msg::CellsTyped("b2:b4".to_owned()));
    state.update(Msg::ReasonTyped(" Audited ".to_owned()));
    state.update(Msg::MemberToggled(TOM));
    state.update(Msg::MemberToggled(NOE));
    state.update(Msg::MemberToggled(TOM));
    assert_eq!(
        state.update(Msg::SavePressed),
        Some(ProtectionWrite::Add {
            sheet_id: Id::<Sheet>::from_text("s0".to_owned()),
            range: range("B2:B4"),
            terms: ProtectionTerms {
                allowed: vec![NOE],
                description: "Audited".to_owned(),
            },
        })
    );
    assert_eq!(state.draft(), None);
}

/// `TRAME-UI-309`: a change starts from what is stored, leaves the list for
/// the time of the change, and offers no box for the author.
#[test]
fn a_change_starts_from_the_stored_protection() {
    let mut state = over_the_sheet(ZOE);
    state.update(Msg::EditPressed(pid("p1")));
    assert!(state.lines().is_empty());
    assert_eq!(names(&state), ["Noé"]);
    state.update(Msg::MemberToggled(NOE));
    assert_eq!(
        state.update(Msg::SavePressed),
        Some(ProtectionWrite::Update {
            sheet_id: Id::<Sheet>::from_text("s0".to_owned()),
            id: pid("p1"),
            range: range("C2:C8"),
            terms: ProtectionTerms {
                allowed: vec![],
                description: "Agreed with the bank".to_owned(),
            },
        })
    );
    state.update(Msg::EditPressed(pid("p1")));
    assert_eq!(state.update(Msg::CancelPressed), None);
    assert_eq!(state.lines().len(), 1);
}

/// `TRAME-UI-310`: a text that names no cells is said, and nothing the user
/// typed is lost.
#[test]
fn a_text_that_names_no_cells_keeps_the_form_open() {
    let mut state = over_the_sheet(LEA);
    state.update(Msg::AddPressed(range("B2")));
    state.update(Msg::CellsTyped("Prices".to_owned()));
    assert_eq!(state.update(Msg::SavePressed), None);
    let draft = state.draft().expect("the form stays");
    assert_eq!(draft.cells, "Prices");
    assert_eq!(draft.cells_read, CellsRead::Unreadable);
    state.update(Msg::CellsTyped("B3".to_owned()));
    assert_eq!(state.draft().map(|d| d.cells_read), Some(CellsRead::Fine));
}

/// `CHROME-695`: a peer who changes or removes the protection takes nothing
/// the user typed. The save of a removed one makes a new one.
#[test]
fn a_peer_takes_nothing_the_user_typed() {
    let mut state = over_the_sheet(LEA);
    state.update(Msg::EditPressed(pid("p1")));
    state.update(Msg::ReasonTyped("Final".to_owned()));
    let mut moved = listed(LEA);
    moved.entries[0].terms.description = "Draft".to_owned();
    state.update(Msg::Listed(sheet("s0"), moved.clone()));
    assert_eq!(state.draft().map(|d| d.reason.as_str()), Some("Final"));
    moved.entries.clear();
    state.update(Msg::Listed(sheet("s0"), moved));
    assert_eq!(state.draft().map(|d| d.reason.as_str()), Some("Final"));
    assert!(matches!(
        state.update(Msg::SavePressed),
        Some(ProtectionWrite::Add { .. })
    ));
}

/// `TRAME-UI-309`: another sheet closes the form, whose cells it does not
/// hold.
#[test]
fn another_sheet_closes_the_form() {
    let mut state = over_the_sheet(LEA);
    state.update(Msg::EditPressed(pid("p1")));
    state.update(Msg::Listed(sheet("s1"), SheetProtections::default()));
    assert_eq!(state.draft(), None);
}

/// `TRAME-UI-308`: the bin of a line removes the protection.
#[test]
fn the_bin_removes_the_protection() {
    assert_eq!(
        over_the_sheet(LEA).update(Msg::RemovePressed(pid("p1"))),
        Some(ProtectionWrite::Remove {
            sheet_id: Id::<Sheet>::from_text("s0".to_owned()),
            id: pid("p1"),
        })
    );
}
