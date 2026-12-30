//! The decisions of the version history, with no browser.

use super::*;
use ambre_core::{Authored, DocVersionKind, Instant};

fn version(name: Option<&str>) -> DocVersion {
    DocVersion {
        id: Id::mint(),
        at: Instant::<Authored>::new(1_000),
        kind: DocVersionKind::Automatic,
        name: name.map(|name| Validated::parse(name).expect("a name")),
        by: None,
        author: None,
    }
}

/// An open history that lists `versions`.
fn listing(versions: &[DocVersion]) -> State {
    let mut state = State::default();
    assert_eq!(
        state.update(Msg::Opened),
        [Ask::Send(VersionRequest::Watch(VersionList::Shown))]
    );
    state.update(Msg::Told(VersionAnswer::Listed(versions.to_vec())));
    state
}

/// The history once the canvas shows `version`, with the identity it shows.
fn showing(state: &mut State, version: Id<id::DocVersion>) -> Id<Document> {
    let view = Id::<Document>::mint();
    state.update(Msg::Picked(version));
    let asks = state.update(Msg::Told(VersionAnswer::Opened {
        version,
        outcome: Ok(view),
    }));
    assert_eq!(
        asks,
        [Ask::ShowVersion(view), Ask::Send(VersionRequest::Show)]
    );
    view
}

/// `VERSION-019`: the list is asked once as it shows, and a change told after
/// it closed is not kept.
#[test]
fn the_list_shows_what_was_told() {
    let versions = [version(Some("Sent")), version(None)];
    let mut state = listing(&versions);
    assert!(state.update(Msg::Opened).is_empty(), "it is open");
    assert_eq!(state.listed().as_deref(), Some(&versions[..]));
    state.update(Msg::NamedOnly(Kept::Named));
    assert_eq!(state.listed().as_deref(), Some(&versions[..1]));
    assert_eq!(
        state.update(Msg::Closed),
        [Ask::Send(VersionRequest::Watch(VersionList::Hidden))]
    );
    assert!(state.update(Msg::Closed).is_empty());
    state.update(Msg::Opened);
    assert_eq!(state.listed(), None, "the list waits for its answer");
}

/// `VERSION-022`: a version saved or renamed takes the name typed, trimmed. A
/// blank one is not sent.
#[test]
fn a_name_is_sent_once_it_follows_the_rule() {
    let named = version(Some("Sent"));
    let mut state = listing(std::slice::from_ref(&named));
    state.update(Msg::NamePressed(Naming::New));
    assert_eq!(state.typed(), "");
    state.update(Msg::Typed("   ".to_owned()));
    assert!(state.update(Msg::Named).is_empty());
    assert_eq!(state.naming(), Some(Naming::New), "the form stays");
    state.update(Msg::Typed(" Signed ".to_owned()));
    let name: Validated<DocVersionName> = Validated::parse("Signed").expect("a name");
    assert_eq!(
        state.update(Msg::Named),
        [
            Ask::Send(VersionRequest::Save { name }),
            Ask::Say(Said::Saved)
        ]
    );
    assert_eq!(state.naming(), None);

    state.update(Msg::NamePressed(Naming::Of(named.id)));
    assert_eq!(state.typed(), "Sent", "the name it has");
    state.update(Msg::Typed("Paid".to_owned()));
    let name: Validated<DocVersionName> = Validated::parse("Paid").expect("a name");
    assert_eq!(
        state.update(Msg::Named),
        [Ask::Send(VersionRequest::Rename {
            version: named.id,
            name
        })]
    );
    state.update(Msg::NamePressed(Naming::New));
    assert!(state.update(Msg::NameCancelled).is_empty());
    assert_eq!(state.naming(), None);
}

/// `VERSION-005`: the canvas goes to a version once it is read, straight to
/// the next one, and back to the document.
#[test]
fn the_canvas_goes_from_version_to_version() {
    let versions = [version(Some("One")), version(Some("Two"))];
    let (one, two) = (versions[0].id, versions[1].id);
    let mut state = listing(&versions);
    let first = showing(&mut state, one);
    assert_eq!(state.view(), Some(first));
    assert!(state.update(Msg::Picked(one)).is_empty(), "it shows");
    assert_eq!(
        state.update(Msg::Picked(two)),
        [Ask::Send(VersionRequest::Open { version: two })],
        "the document does not flash between the two"
    );
    assert_eq!(state.view(), Some(first));
    assert_eq!(state.shown().map(|v| v.id), Some(two));
    let second = Id::<Document>::mint();
    state.update(Msg::Told(VersionAnswer::Opened {
        version: two,
        outcome: Ok(second),
    }));
    assert_eq!(state.view(), Some(second));
    assert_eq!(
        state.update(Msg::BackPressed),
        [Ask::ShowDocument, Ask::Send(VersionRequest::Close)]
    );
    assert_eq!(state.view(), None);
    assert_eq!(state.shown(), None);
}

/// `VERSION-006`: a version that does not open says why, and the canvas shows
/// the document. An answer nobody waits for changes nothing.
#[test]
fn a_version_that_does_not_open_says_why() {
    let versions = [version(None), version(None)];
    let mut state = listing(&versions);
    state.update(Msg::Picked(versions[0].id));
    let failed = |version| {
        Msg::Told(VersionAnswer::Opened {
            version,
            outcome: Err(VersionFailure::NotFetched),
        })
    };
    assert!(state.update(failed(versions[1].id)).is_empty());
    assert_eq!(state.trouble(), None);
    assert_eq!(
        state.update(failed(versions[0].id)),
        [Ask::Send(VersionRequest::Close)]
    );
    assert_eq!(state.trouble(), Some(VersionFailure::NotFetched));
    assert_eq!(state.stage(), Stage::Current);

    showing(&mut state, versions[0].id);
    assert_eq!(state.trouble(), None, "a new try says nothing yet");
    state.update(Msg::Picked(versions[1].id));
    assert_eq!(
        state.update(failed(versions[1].id)),
        [Ask::ShowDocument, Ask::Send(VersionRequest::Close)]
    );
}

/// `VERSION-008`, `VERSION-011`: a restore asks first, then goes back to the
/// document with a notice that undoes it.
#[test]
fn a_restore_asks_first() {
    let listed = version(Some("Sent"));
    let mut state = listing(std::slice::from_ref(&listed));
    state.update(Msg::RestorePressed);
    assert!(!state.asks_restore(), "nothing to restore");
    showing(&mut state, listed.id);
    state.update(Msg::RestorePressed);
    assert!(state.asks_restore());
    state.update(Msg::RestoreCancelled);
    assert!(state.update(Msg::RestoreConfirmed).is_empty());
    state.update(Msg::RestorePressed);
    assert_eq!(
        state.update(Msg::RestoreConfirmed),
        [Ask::Send(VersionRequest::Restore)]
    );
    // The dialog closes, which its cancel hears too.
    assert!(state.update(Msg::RestoreCancelled).is_empty());
    assert_eq!(
        state.update(Msg::Told(VersionAnswer::Restored(Ok(())))),
        [
            Ask::ShowDocument,
            Ask::Send(VersionRequest::Close),
            Ask::Say(Said::Restored)
        ]
    );
    assert_eq!(
        state.update(Msg::RestoreUndone),
        [Ask::Send(VersionRequest::UndoRestore)]
    );
}

/// `VERSION-008`: a restore the document refused leaves the version on the
/// canvas and says so.
#[test]
fn a_refused_restore_is_said() {
    let listed = version(None);
    let mut state = listing(std::slice::from_ref(&listed));
    let view = showing(&mut state, listed.id);
    state.update(Msg::RestorePressed);
    state.update(Msg::RestoreConfirmed);
    assert_eq!(
        state.update(Msg::Told(VersionAnswer::Restored(Err(
            VersionFailure::Refused
        )))),
        [Ask::Say(Said::NotRestored)]
    );
    assert_eq!(state.view(), Some(view));
}

/// `VERSION-010`: a deleted version leaves the canvas too, and its notice puts
/// it back.
#[test]
fn a_deleted_version_leaves_the_canvas() {
    let listed = version(Some("Sent"));
    let version = listed.id;
    let mut state = listing(std::slice::from_ref(&listed));
    showing(&mut state, version);
    assert_eq!(
        state.update(Msg::DeletePressed(version)),
        [
            Ask::ShowDocument,
            Ask::Send(VersionRequest::Close),
            Ask::Send(VersionRequest::Delete { version }),
            Ask::Say(Said::Deleted(version))
        ]
    );
    assert_eq!(
        state.update(Msg::DeleteUndone(version)),
        [Ask::Send(VersionRequest::PutBack { version })]
    );
}

/// `VERSION-021`: a copy from the list leaves the document on the canvas, and
/// a copy of the open version takes it as it is.
#[test]
fn a_copy_takes_the_version() {
    let versions = [version(Some("One")), version(Some("Two"))];
    let (one, two) = (versions[0].id, versions[1].id);
    let mut state = listing(&versions);
    assert!(state.update(Msg::CopyPressed).is_empty());
    assert_eq!(
        state.update(Msg::CopyOf(one)),
        [Ask::Send(VersionRequest::Open { version: one })]
    );
    assert_eq!(state.marked(), None, "the list marks the current one");
    let view = Id::<Document>::mint();
    let opened = |version, view| {
        Msg::Told(VersionAnswer::Opened {
            version,
            outcome: Ok(view),
        })
    };
    assert_eq!(
        state.update(opened(one, view)),
        [Ask::Copy(view), Ask::Send(VersionRequest::Close)]
    );
    assert_eq!(state.view(), None);

    let shown = showing(&mut state, one);
    assert_eq!(state.update(Msg::CopyPressed), [Ask::Copy(shown)]);
    assert_eq!(state.update(Msg::CopyOf(one)), [Ask::Copy(shown)]);
    state.update(Msg::CopyOf(two));
    let view = Id::<Document>::mint();
    assert_eq!(
        state.update(opened(two, view)),
        [
            Ask::ShowVersion(view),
            Ask::Send(VersionRequest::Show),
            Ask::Copy(view)
        ]
    );
}

/// `VERSION-007`: a page that goes to another document forgets the version,
/// which the Logic thread dropped with its document.
#[test]
fn another_document_starts_with_no_version() {
    let listed = version(Some("Sent"));
    let mut state = listing(std::slice::from_ref(&listed));
    state.update(Msg::NamedOnly(Kept::Named));
    showing(&mut state, listed.id);
    assert!(state.update(Msg::Left).is_empty());
    assert_eq!(state.view(), None);
    assert_eq!(state.open(), Listing::Closed);
    assert_eq!(state.named_only(), Kept::Named);
}
