use super::*;

const COPY: StaticKey<Commands> = StaticKey::new("t.copy");
const CUT: StaticKey<Commands> = StaticKey::new("t.cut");

/// `CHROME-701`: a reader gets the commands the list names, and no other. A
/// user who can write gets each of them.
#[test]
fn a_command_no_list_names_stays_hidden_from_a_reader() {
    let owner = Owner::new();
    owner.set();
    let access = PageAccess::new(&[COPY]);
    let offered = || [access.offers(COPY), access.offers(CUT)];
    assert_eq!(offered(), [true, true]);
    access.set(Writing::ReadOnly);
    assert_eq!(offered(), [true, false]);
    access.set(Writing::Allowed);
    assert_eq!(offered(), [true, true]);
}

/// A page that binds no document hides nothing.
#[test]
fn a_page_without_a_document_hides_nothing() {
    let access = PageAccess::default();
    access.set(Writing::ReadOnly);
    assert!(access.offers(CUT));
}
