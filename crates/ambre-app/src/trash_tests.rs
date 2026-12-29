use super::*;
use ambre_bus::{ApiFailure, ApiRequest, Role, TrashStay};
use ambre_core::Members;

/// 2026-12-25, at noon.
const NOW: u64 = 1_798_200_000_000;
const DAY: u64 = 86_400_000;

fn named(name: &str) -> Validated<Name> {
    Validated::parse(name).unwrap()
}

/// A document deleted `days` ago, which counts `stored` bytes.
fn deleted(name: Option<&str>, days: u64, stored: Option<u64>) -> DocumentSummary {
    let at = NOW - days * DAY;
    DocumentSummary {
        document_id: Id::mint(),
        doc_type: DocType::Prose,
        name: name.map(named),
        role: Role::Owner,
        owner: None,
        updated_at: None,
        member_count: Count::<Members>::ONE,
        expires_at: Some(Instant::new(at + TRASH_DELAY.get() * 1_000)),
        trashed: Some(TrashStay {
            at: Instant::new(at),
            stored: stored.map(Count::new),
        }),
    }
}

/// Send `ask`, and answer the id it waits under.
fn sent(trash: &mut Trash, ask: Ask) -> Seq<Request> {
    let id = ambre_bus::next_request();
    trash.asked(id, ask);
    id
}

fn rest(id: Seq<Request>, evt: RestEvent) -> UiEvent {
    UiEvent::Rest { id: Some(id), evt }
}

fn refused(id: Seq<Request>) -> UiEvent {
    UiEvent::ApiError {
        id: Some(id),
        request: ApiRequest::Rest,
        failure: ApiFailure::NoAnswer,
    }
}

/// A trash whose listing answered `documents`.
fn listed(documents: Vec<DocumentSummary>) -> Trash {
    let mut trash = Trash::default();
    let id = sent(&mut trash, Ask::Trash(TrashAct::List));
    assert_eq!(
        trash.answer(&rest(id, RestEvent::TrashList { documents })),
        []
    );
    trash
}

fn names(trash: &Trash) -> Vec<Option<&str>> {
    trash
        .docs()
        .iter()
        .map(|d| d.name.as_ref().map(Validated::as_str))
        .collect()
}

/// `CHROME-657`: the undo shows once the relay took the delete, and names the
/// document. A refused delete brings its row back. A delete this page never
/// asked, such as one of a copy that failed, says nothing.
#[test]
fn a_delete_offers_its_undo_once_the_relay_took_it() {
    let mut trash = Trash::default();
    let document_id = Id::mint();
    let ask = |name: Option<&str>| Ask::Delete {
        document_id,
        name: name.map(named),
    };
    let done = RestEvent::DocumentDeleted { document_id };
    for (name, text) in [
        (Some("Budget 2027"), "\"Budget 2027\" is in the trash."),
        (Some("  "), "The document is in the trash."),
        (None, "The document is in the trash."),
    ] {
        let id = sent(&mut trash, ask(name));
        let ev = rest(id, done.clone());
        assert!(trash.awaits(&ev));
        assert_eq!(
            trash.answer(&ev),
            [Follow::Deleted {
                document_id,
                text: text.to_owned()
            }]
        );
        assert!(!trash.awaits(&ev), "one answer settles it");
    }
    let id = sent(&mut trash, ask(None));
    assert_eq!(trash.answer(&refused(id)), [Follow::ListDocuments]);
    assert_eq!(trash.answer(&rest(ambre_bus::next_request(), done)), []);
}

/// `CHROME-658`, `CHROME-669`: a row leaves the trash with the press, and a refusal reads
/// the trash again. An answer reads the list of documents, which holds the
/// one that came back and the space the user has.
#[test]
fn the_rows_of_the_trash_follow_a_press_at_once() {
    let docs = [
        deleted(Some("a"), 0, None),
        deleted(Some("b"), 1, None),
        deleted(Some("c"), 2, None),
    ];
    let mut trash = listed(docs.to_vec());
    let back = sent(
        &mut trash,
        Ask::Trash(TrashAct::Restore(docs[0].document_id)),
    );
    assert_eq!(names(&trash), [Some("b"), Some("c")]);
    let gone = sent(&mut trash, Ask::Trash(TrashAct::Erase(docs[2].document_id)));
    assert_eq!(names(&trash), [Some("b")]);
    let empty = sent(&mut trash, Ask::Trash(TrashAct::Empty));
    assert!(names(&trash).is_empty());
    assert_eq!(
        trash.answer(&rest(back, RestEvent::TrashChanged)),
        [Follow::ListDocuments, Follow::ListTrash]
    );
    for id in [gone, empty] {
        assert_eq!(trash.answer(&refused(id)), [Follow::ListTrash]);
    }
}

/// `CHROME-710`: a listing the relay read before a press never brings the row
/// back, whether it answers before the press or after it. The answer of the
/// press reads the trash again, and that listing stands. Two listings that
/// answer out of order leave the later one.
#[test]
fn a_listing_sent_before_a_press_brings_no_row_back() {
    let docs = vec![deleted(Some("a"), 0, None)];
    let list = Ask::Trash(TrashAct::List);
    let gone = Ask::Trash(TrashAct::Erase(docs[0].document_id));
    let old = |id| {
        rest(
            id,
            RestEvent::TrashList {
                documents: docs.clone(),
            },
        )
    };
    let none = |id| rest(id, RestEvent::TrashList { documents: vec![] });
    for listing_first in [true, false] {
        let mut trash = listed(docs.clone());
        let before = sent(&mut trash, list.clone());
        let press = sent(&mut trash, gone.clone());
        let during = sent(&mut trash, list.clone());
        let done = rest(press, RestEvent::TrashChanged);
        let mut again = Vec::new();
        if !listing_first {
            again = trash.answer(&done);
        }
        trash.answer(&old(before));
        assert!(names(&trash).is_empty(), "{listing_first}");
        if listing_first {
            trash.answer(&old(during));
            assert!(names(&trash).is_empty());
            again = trash.answer(&done);
        }
        assert_eq!(again, [Follow::ListDocuments, Follow::ListTrash]);
        let after = sent(&mut trash, list.clone());
        trash.answer(&none(after));
        if !listing_first {
            trash.answer(&old(during));
        }
        assert!(names(&trash).is_empty(), "{listing_first}");
        assert!(matches!(trash.held(), Held::Listed(_)));
    }
}

/// `CHROME-666`: until the relay answers, the trash is unread, never empty. A
/// first listing that fails says so, and a later one keeps the rows.
#[test]
fn a_trash_that_did_not_load_never_reads_as_empty() {
    let mut trash = Trash::default();
    let id = sent(&mut trash, Ask::Trash(TrashAct::List));
    assert!(matches!(trash.held(), Held::Unread));
    trash.answer(&refused(id));
    assert!(matches!(trash.held(), Held::Failed));
    sent(&mut trash, Ask::Trash(TrashAct::List));
    assert!(matches!(trash.held(), Held::Unread), "a retry waits again");

    let mut trash = listed(vec![deleted(Some("a"), 0, None)]);
    let id = sent(&mut trash, Ask::Trash(TrashAct::List));
    trash.answer(&refused(id));
    assert_eq!(names(&trash), [Some("a")]);
}

/// `CHROME-659`: a row gives the day of the delete and the days left, short
/// inside the last seven. The lead gives the space the whole trash holds, and
/// none on an instance that counts none.
#[test]
fn the_trash_says_how_long_a_document_waits_and_what_it_holds() {
    let now = Instant::<UnixMs>::new(NOW);
    let row = |days| {
        let doc = deleted(None, days, None);
        (deleted_on(&doc, now), time_left(&doc, now))
    };
    let text = |s: &str| s.to_owned();
    assert_eq!(
        row(0),
        (text("Today"), (text("Erased in 30 days"), Urgency::Later))
    );
    assert_eq!(
        row(11),
        (
            text("14\u{a0}Dec"),
            (text("Erased in 19 days"), Urgency::Later)
        )
    );
    assert_eq!(row(23).1, (text("Erased in 7 days"), Urgency::Soon));
    assert_eq!(row(29).1, (text("Erased in 1 day"), Urgency::Soon));
    // The relay erases on its next pass, so a late row still counts one day.
    assert_eq!(row(31).1, (text("Erased in 1 day"), Urgency::Soon));

    let held = listed(vec![
        deleted(None, 0, Some(9_600_000)),
        deleted(None, 1, Some(1_500_000)),
    ]);
    assert_eq!(counted(&held), "2 documents");
    assert!(
        lead(&held).ends_with("Until then it counts in your storage: 11\u{a0}MB."),
        "{}",
        lead(&held)
    );
    assert_eq!(
        empty_words(&held),
        "The server erases 2 documents (11\u{a0}MB), with the pictures and the history. \
         Nobody can restore them."
    );
    let uncounted = listed(vec![deleted(None, 0, None)]);
    assert_eq!(
        lead(&uncounted),
        "A deleted document waits 30 days, then the server erases it."
    );
}

/// `CHROME-668`: the page of a document in the trash waits for the trash of
/// the user, which tells an owner from a member. The relay names an erased
/// document alone.
#[test]
fn the_page_of_a_deleted_document_tells_an_owner_from_a_member() {
    let mine = deleted(Some("Letter"), 0, None);
    let (id, other) = (mine.document_id, Id::mint());
    let mut trash = Trash::default();
    let ev = UiEvent::DocumentTrash {
        document_id: id,
        state: TrashState::InTrash,
    };
    assert_eq!(
        trash.answer(&ev),
        [Follow::ListDocuments, Follow::ListTrash]
    );
    assert_eq!(trash.card(id, TrashState::InTrash), None);
    assert_eq!(trash.refusal(id, TrashState::InTrash), "In the trash");
    let trash = listed(vec![mine]);
    let card = trash.card(id, TrashState::InTrash).unwrap();
    assert_eq!(card.head(), "This document is in your trash");
    assert_eq!(
        card.body(),
        "You can restore it whole until 24\u{a0}Jan\u{a0}2027. Then the server erases it."
    );
    assert_eq!(trash.card(other, TrashState::InTrash), Some(Card::Theirs));
    assert_eq!(trash.card(id, TrashState::Erased), Some(Card::Erased));
    assert_eq!(trash.card(id, TrashState::Restored), None);

    // While a newer listing is on its way, an older one decides nothing.
    let mut trash = trash;
    let again = sent(&mut trash, Ask::Trash(TrashAct::List));
    assert_eq!(trash.card(other, TrashState::InTrash), None);
    trash.answer(&refused(again));
    assert_eq!(trash.card(other, TrashState::InTrash), Some(Card::Theirs));
}

/// `CHROME-664`: a copy that is whole names itself and offers to open. A copy
/// that failed says why, and offers nothing.
#[test]
fn a_copy_says_when_it_is_ready_and_why_it_is_not() {
    let mut trash = Trash::default();
    let ask = Ask::Copy {
        source: Id::mint(),
        doc_type: DocType::Trame,
        name: named("Copy of Budget"),
    };
    let copy = Id::mint();
    let id = sent(&mut trash, ask.clone());
    assert_eq!(
        trash.answer(&UiEvent::Duplicated {
            id,
            outcome: Ok(copy)
        }),
        [
            Follow::ListDocuments,
            Follow::Copied {
                document_id: copy,
                doc_type: DocType::Trame,
                text: "\"Copy of Budget\" is ready.".to_owned(),
            }
        ]
    );
    for (failure, says) in [
        (DuplicateFailure::StorageFull, "your storage is full."),
        (DuplicateFailure::Unreadable, "could not read it whole."),
        (DuplicateFailure::Relay(ApiFailure::NoAnswer), "."),
    ] {
        let id = sent(&mut trash, ask.clone());
        let next = trash.answer(&UiEvent::Duplicated {
            id,
            outcome: Err(failure),
        });
        let [Follow::NotCopied(text)] = next.as_slice() else {
            panic!("{next:?}");
        };
        assert!(text.starts_with("The document was not copied: "), "{text}");
        assert!(text.ends_with(says), "{text}");
    }
}

/// `CHROME-665`: a copy takes its name in the language of the reader, within
/// the budget of a name. It never stores the placeholder of an unnamed one.
#[test]
fn a_copy_takes_a_name_that_fits_in_the_language_of_the_reader() {
    use ambre_chrome::commands::{Locale, show_locale};
    let of = |name: Option<&str>| copy_name(name.map(named).as_ref()).into_string();
    assert_eq!(of(Some("Budget")), "Copy of Budget");
    assert_eq!(of(None), "Copy");
    assert_eq!(of(Some(" ")), "Copy");
    let long = of(Some(&"\u{e9}".repeat(ambre_core::NAME_MAX_CHARS)));
    assert_eq!(long.chars().count(), ambre_core::NAME_MAX_CHARS);
    assert!(long.starts_with("Copy of \u{e9}") && long.ends_with('\u{2026}'));
    show_locale(Locale::Fr);
    let french = (of(Some("Budget")), of(None));
    show_locale(Locale::En);
    assert_eq!(french, ("Copie de Budget".to_owned(), "Copie".to_owned()));
}

/// Each ask leaves as the command of its own request.
#[test]
fn an_ask_leaves_under_its_request() {
    let id = ambre_bus::next_request();
    let document_id = Id::mint();
    assert!(matches!(
        Ask::Delete { document_id, name: None }.command(id),
        LogicCommand::Rest { id: got, cmd: RestCommand::DeleteDocument { document_id: doc } }
            if got == id && doc == document_id
    ));
    assert!(matches!(
        Ask::Trash(TrashAct::Empty).command(id),
        LogicCommand::Rest { id: got, cmd: RestCommand::Trash(TrashAct::Empty) } if got == id
    ));
    let copy = Ask::Copy {
        source: document_id,
        doc_type: DocType::Toile,
        name: named("Copy"),
    };
    assert!(matches!(
        copy.command(id),
        LogicCommand::Duplicate { id: got, document_id: doc, doc_type: DocType::Toile, .. }
            if got == id && doc == document_id
    ));
}

/// `CHROME-767`: the document list is read again behind the logs this client
/// kept. A trash read before them shows a row with no name, or no row yet, so
/// it is read again too. One whose every row shows a name is not.
#[test]
fn a_trash_read_before_the_kept_logs_is_read_again() {
    let documents = || RestEvent::DocumentList {
        documents: Vec::new(),
        limits: ambre_bus::InstanceLimits::default(),
    };
    let heard = |trash: &mut Trash| trash.answer(&rest(ambre_bus::next_request(), documents()));
    assert_eq!(heard(&mut Trash::default()), [], "a trash nobody opened");

    let mut opening = Trash::default();
    sent(&mut opening, Ask::Trash(TrashAct::List));
    assert_eq!(heard(&mut opening), [Follow::ListTrash]);

    let mut unnamed = listed(vec![
        deleted(Some("Budget"), 1, None),
        deleted(None, 2, None),
    ]);
    assert_eq!(heard(&mut unnamed), [Follow::ListTrash]);

    let mut named = listed(vec![deleted(Some("Budget"), 1, None)]);
    assert_eq!(heard(&mut named), []);
}
