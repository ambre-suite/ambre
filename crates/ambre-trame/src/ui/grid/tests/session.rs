// The editor's half of the pin on its cell (`TRAME-UI-160`).
//
// A commit names the session, never a position.

use super::{CellEditor, at};

use crate::TrameCommand;
use crate::logic::test_support::session;

fn editor(n: u64) -> CellEditor {
    CellEditor::new(
        at(3, 1),
        ambre_core::id::Id::<ambre_core::id::Sheet>::from_text(String::new()),
        session(n),
        String::new(),
    )
}

#[test]
fn a_commit_names_the_session_and_no_position() {
    let editor = editor(7);
    let TrameCommand::CommitCellEdit {
        session: named,
        text,
    } = editor.commit_command("typed".into())
    else {
        panic!("a commit is a session commit");
    };
    assert_eq!((named, text.as_str()), (session(7), "typed"));
}
