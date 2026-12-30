//! The list of versions: what a reader lists, who marked it, and when an
//! automatic one is due.

use super::*;
use crate::authored::{ContainerWriters, Signers};
use ambre_core::id::User;
use loro::ExportMode;

const HOUR: u64 = 60 * 60 * 1_000;

fn at(ms: u64) -> Instant<Authored> {
    Instant::<Authored>::new(ms)
}

fn name(text: &str) -> Validated<DocVersionName> {
    Validated::parse(text.to_owned()).expect("a version name")
}

fn doc(peer: u64) -> LoroDoc {
    let doc = LoroDoc::new();
    doc.set_peer_id(peer).expect("a peer id");
    doc
}

fn listed(doc: &LoroDoc) -> Vec<DocVersion> {
    let (signers, writers) = (Signers::default(), ContainerWriters::default());
    all(doc, &Binder::new(doc, None, &signers, &writers))
}

fn auto(doc: &LoroDoc, ms: u64) -> Id<id::DocVersion> {
    let marked = Marked {
        kind: DocVersionKind::Automatic,
        at: at(ms),
        frontier: &doc.state_frontiers(),
        name: None,
        author: None,
    };
    mark(doc, &marked).expect("a version")
}

fn merge(a: &LoroDoc, b: &LoroDoc) {
    let bytes = b.export(ExportMode::Snapshot).expect("a snapshot");
    a.import(&bytes).expect("a merge");
}

/// `VERSION-001`: the entry names a frontier, and holds no text.
#[test]
fn a_version_holds_its_name_its_time_and_its_frontier() {
    let doc = doc(1);
    doc.get_text("body").insert(0, "word").expect("an edit");
    doc.commit();
    let then = doc.state_frontiers();
    let kind = DocVersionKind::Saved;
    let marked = Marked {
        kind,
        at: at(5),
        frontier: &then,
        name: Some(&name("Sent")),
        author: None,
    };
    let id = mark(&doc, &marked).expect("a version");
    let [version] = listed(&doc).try_into().expect("one version");
    assert_eq!((version.id, version.at, version.kind), (id, at(5), kind));
    assert_eq!(version.name, Some(name("Sent")));
    let frontier = frontier_of(&doc, &id).expect("a frontier");
    assert_eq!(Frontiers::decode(frontier.as_bytes()).expect("reads"), then);
}

/// `VERSION-003`: two members mark at once, and both devices list the same
/// one. A name keeps the other in the list.
#[test]
fn one_automatic_version_shows_per_hour_on_every_device() {
    let (alice, bob) = (doc(1), doc(2));
    auto(&alice, HOUR);
    let near = auto(&bob, HOUR + 60_000);
    auto(&bob, 2 * HOUR);
    merge(&alice, &bob);
    merge(&bob, &alice);
    let times = |doc: &LoroDoc| listed(doc).iter().map(|v| v.at).collect::<Vec<_>>();
    assert_eq!(times(&alice), [at(2 * HOUR), at(HOUR)]);
    assert_eq!(times(&alice), times(&bob));
    rename(&bob, &near, &name("Kept")).expect("a name");
    assert_eq!(times(&bob), [at(2 * HOUR), at(HOUR + 60_000), at(HOUR)]);
}

#[test]
fn an_automatic_version_is_due_after_an_hour_with_none() {
    let doc = doc(1);
    assert_eq!(
        automatic_due(&doc, at(HOUR)),
        at(HOUR),
        "a document with none"
    );
    let id = auto(&doc, HOUR);
    assert_eq!(automatic_due(&doc, at(2 * HOUR - 1)), at(2 * HOUR));
    assert_eq!(automatic_due(&doc, at(2 * HOUR)), at(2 * HOUR));
    delete(&doc, &id).expect("a deletion");
    assert!(
        automatic_due(&doc, at(HOUR + 1)) > at(HOUR + 1),
        "a deleted one counts"
    );
}

/// `VERSION-010`: the entry leaves the list, and comes back as it was.
#[test]
fn a_deleted_version_leaves_the_list_and_comes_back() {
    let doc = doc(1);
    let id = auto(&doc, HOUR);
    let before = listed(&doc);
    delete(&doc, &id).expect("a deletion");
    assert!(listed(&doc).is_empty());
    put_back(&doc, &id).expect("the undo of a deletion");
    assert_eq!(listed(&doc), before);
}

/// `VERSION-016`: the author is the member the session binds to. A name
/// another member wrote over theirs is shown to nobody.
#[test]
fn a_version_names_the_member_who_marked_it() {
    let (alice, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let doc = doc(1);
    let shown = Validated::<DisplayName>::parse("Alice".to_owned()).expect("a name");
    let marked = Marked {
        kind: DocVersionKind::Saved,
        at: at(5),
        frontier: &doc.state_frontiers(),
        name: None,
        author: Some(&shown),
    };
    let id = mark(&doc, &marked).expect("a version");
    let nonce =
        || ambre_core::FixedBytes::from_array([0; ambre_core::authorship::SESSION_NONCE_LEN]);
    let mut signers = Signers::default();
    signers.admit(ambre_core::PeerId::new(1), Some(alice), nonce());
    signers.admit(ambre_core::PeerId::new(2), Some(bob), nonce());
    let writers = ContainerWriters::default();
    let by = |doc: &LoroDoc| {
        let [version] = all(doc, &Binder::new(doc, None, &signers, &writers))
            .try_into()
            .expect("one version");
        (version.by, version.author)
    };
    let other = self::doc(3);
    merge(&other, &doc);
    assert_eq!(by(&other), (Some(alice), Some(shown)));
    let mallory = self::doc(2);
    merge(&mallory, &doc);
    let entry = entry(&mallory, &id).expect("the entry");
    entry
        .insert(VersionKey::Author, "Alice (admin)")
        .expect("a claim");
    mallory.commit();
    merge(&other, &mallory);
    assert_eq!(by(&other), (None, None));
}

/// `VERSION-014`: a peer writes what it likes in the list.
#[test]
fn an_entry_a_peer_wrote_wrong_is_not_listed() {
    let doc = doc(1);
    let root = list(&doc);
    root.insert("not an id", 1).expect("a stray key");
    let id = Id::<id::DocVersion>::mint();
    root.insert(&id.to_string(), "text").expect("no map");
    for (key, wrong) in [
        (VersionKey::At, LoroValue::from("noon")),
        (VersionKey::Kind, LoroValue::from(99)),
        (VersionKey::Frontier, LoroValue::from("none")),
    ] {
        let id = auto(&doc, HOUR);
        let entry = entry(&doc, &id).expect("an entry");
        entry.insert(key, wrong).expect("a wrong value");
    }
    doc.commit();
    assert!(listed(&doc).is_empty());
    assert_eq!(automatic_due(&doc, at(3 * HOUR)), at(3 * HOUR));
}
