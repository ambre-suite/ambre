use super::*;
use ambre_bus::{Col, Row};
use ambre_core::index::Pos;
use ambre_core::{IdCounter, PeerId};

fn cell(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col))
}

/// A thread minted from `n`, on `at`, with no reply.
fn thread(n: u64, at: Option<CellPos>) -> CellThread {
    CellThread {
        id: Id::<Thread>::mint_from(PeerId::new(n), IdCounter::ZERO),
        at,
        state: ThreadState::Open,
        replies: Vec::new(),
    }
}

/// `TRAME-UI-222`: the section keeps the threads of the active cell, in
/// the sheet's order, and none of another cell nor of a gone cell.
#[test]
fn the_section_shows_the_threads_of_the_active_cell_alone() {
    let all = [
        thread(1, Some(cell(1, 1))),
        thread(2, Some(cell(2, 1))),
        thread(3, None),
        thread(4, Some(cell(1, 1))),
    ];
    let shown = threads_at(&all, cell(1, 1));
    assert_eq!(shown, [all[0].clone(), all[3].clone()]);
    assert!(threads_at(&all, cell(5, 5)).is_empty());
}

/// `TRAME-UI-224`: each control becomes its comment command, stamped
/// with the chrome's clock. A blank comment or reply sends nothing.
#[test]
fn each_control_becomes_its_comment_command() {
    let now = Instant::<Authored>::new(42);
    let id = thread(1, None).id;
    let add = CommentIntent::Add {
        text: "why?".into(),
    }
    .command(now);
    assert!(
        matches!(&add, Some(TrameCommand::AddComment { text, now: at }) if text == "why?" && *at == now),
        "{add:?}"
    );
    let reply = CommentIntent::Reply {
        thread: id.clone(),
        text: "because".into(),
    }
    .command(now);
    assert!(
        matches!(&reply, Some(TrameCommand::ReplyComment { thread, text, now: at })
            if *thread == id && text == "because" && *at == now),
        "{reply:?}"
    );
    let resolve = CommentIntent::SetState {
        thread: id.clone(),
        state: ThreadState::Resolved,
    }
    .command(now);
    assert!(
        matches!(&resolve, Some(TrameCommand::SetCommentState { thread, state: ThreadState::Resolved })
            if *thread == id),
        "{resolve:?}"
    );
    let delete = CommentIntent::Delete { thread: id.clone() }.command(now);
    assert!(
        matches!(&delete, Some(TrameCommand::DeleteComment { thread }) if *thread == id),
        "{delete:?}"
    );
    assert!(
        CommentIntent::Add { text: "  ".into() }
            .command(now)
            .is_none()
    );
    let blank = CommentIntent::Reply {
        thread: id,
        text: String::new(),
    };
    assert!(blank.command(now).is_none());
}
