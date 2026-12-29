use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Comment, Footnote, Id, Suggestion};
use loro::{ExportMode, LoroDoc, LoroValue};

use super::Roots;
use crate::logic::document::{self, Root};

/// The binder of a document no session writes.
fn binder(document: &LoroDoc) -> ambre_crdt::authored::Binder<'_> {
    static NONE: std::sync::LazyLock<ambre_crdt::authored::Signers> =
        std::sync::LazyLock::new(ambre_crdt::authored::Signers::default);
    let touched: &'static ambre_crdt::authored::ContainerWriters = Box::leak(Box::default());
    ambre_crdt::authored::Binder::new(document, None, &NONE, touched)
}

/// A document with operations in `annots` alone: no tree, no `meta`.
fn annotations_alone() -> LoroDoc {
    let document = LoroDoc::new();
    document::annots(&document)
        .insert("committed", 1)
        .expect("the map takes a value");
    document.commit();
    document
}

/// Every reader that opens the tree or `meta`, once each.
fn read_all(document: &LoroDoc, roots: &Roots) {
    assert!(document::blocks_read(document, roots).is_none());
    assert!(document::meta_read(document, roots).is_none());
    let _ = document::read_bands(document, roots);
    let _ = document::read_page_format(document, roots);
    let _ = document::read_defaults(document, roots);
    let _ = document::read_locale(document, roots);
    let _ = document::read_updated_at(document, roots);
    let count = crate::logic::document::count::compute_word_count(document, roots);
    assert_eq!(count, crate::message::WordCount::default());
}

/// The names of the roots the document state holds.
fn root_names(document: &LoroDoc) -> Vec<String> {
    match document.get_deep_value() {
        LoroValue::Map(map) => map.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

/// `PROSE-142`: a read of a document with no tree attaches no root. The
/// frontiers, the pending operations, the roots of the state and the
/// encoded bytes stay as they were.
#[test]
fn a_read_of_a_document_with_no_tree_attaches_no_root() {
    let document = annotations_alone();
    let roots = Roots::watch(&document);
    assert!(!roots.holds(Root::Blocks));
    assert!(!roots.holds(Root::Meta));
    // A write still in its transaction: the reads must leave it there.
    document::annots(&document)
        .insert("pending", 2)
        .expect("the map takes a value");
    let frontiers = document.state_frontiers();
    let pending = document.get_pending_txn_len();
    assert!(pending > 0, "one write waits in the transaction");
    read_all(&document, &roots);
    assert_eq!(document.state_frontiers(), frontiers);
    assert_eq!(document.get_pending_txn_len(), pending);

    // The export commits, so the bytes are compared on a second copy
    // with nothing pending.
    let settled = annotations_alone();
    let roots = Roots::watch(&settled);
    let names = root_names(&settled);
    let snapshot = settled.export(ExportMode::Snapshot).expect("a snapshot");
    let updates = settled
        .export(ExportMode::all_updates())
        .expect("the updates");
    read_all(&settled, &roots);
    assert_eq!(root_names(&settled), names);
    assert!(!names.iter().any(|name| name == Root::Blocks.as_str()));
    assert!(!names.iter().any(|name| name == Root::Meta.as_str()));
    assert_eq!(settled.export(ExportMode::Snapshot).ok(), Some(snapshot));
    assert_eq!(
        settled.export(ExportMode::all_updates()).ok(),
        Some(updates)
    );
}

/// A reader of the tree, named so a failure names the reader.
type Reader = (&'static str, fn(&LoroDoc, &Roots));

/// Every reader that walks the block tree, beyond [`read_all`]. They
/// read the blocks of a thread or a suggestion, the footnote calls, the
/// references, the links and the tables of contents.
const TREE_READERS: [Reader; 12] = [
    ("comment::text_blocks", |document, roots| {
        assert!(crate::logic::document::comment::text_blocks(document, roots).is_empty());
    }),
    ("suggest::text_blocks", |document, roots| {
        assert!(crate::logic::document::suggest::text_blocks(document, roots).is_empty());
    }),
    ("document::anchors", |document, roots| {
        let read = |root| document::anchors(document, roots, root, |value| Some(value.to_owned()));
        assert!(read(crate::logic::document::mark::MarkRoot::Footnote).is_empty());
        assert!(read(crate::logic::document::mark::MarkRoot::CrossRef).is_empty());
    }),
    ("note::footnote_calls", |document, roots| {
        assert!(crate::logic::document::note::footnote_calls(document, roots).is_empty());
    }),
    ("note::ordinals", |document, roots| {
        assert!(crate::logic::document::note::ordinals(document, roots).is_empty());
    }),
    ("comment::threads", |document, roots| {
        assert!(
            crate::logic::document::comment::threads(document, roots, &binder(document)).is_empty()
        );
    }),
    ("suggest::pending", |document, roots| {
        assert!(
            crate::logic::document::suggest::pending(document, roots, &binder(document)).is_empty()
        );
    }),
    ("link::links", |document, roots| {
        assert!(crate::logic::document::link::links(document, roots).is_empty());
    }),
    ("xref::resolve", |document, roots| {
        let kind = crate::message::CrossRefKind::Number;
        let target = crate::message::CrossRefTarget::Block(crate::logic::outcome::block_id(
            loro::TreeID::new(1, 0),
        ));
        assert!(
            crate::logic::document::xref::resolve(
                document,
                roots,
                (
                    &|_| None,
                    &crate::logic::document::xref::Ordinals::default()
                ),
                target,
                &kind
            )
            .is_none()
        );
    }),
    ("xref::resolve_all", |document, roots| {
        assert!(crate::logic::document::xref::resolve_all(document, roots, None).is_empty());
    }),
    ("toc::all", |document, roots| {
        assert!(
            crate::logic::document::toc::all(
                document,
                roots,
                &crate::logic::layout::pass::PageLayout::default()
            )
            .is_empty()
        );
    }),
    ("toc::one", |document, roots| {
        let toc = loro::TreeID::new(1, 0);
        assert!(
            crate::logic::document::toc::one(
                document,
                roots,
                &crate::logic::layout::pass::PageLayout::default(),
                &toc
            )
            .is_none()
        );
    }),
];

/// `PROSE-142`: each reader of the tree, alone, on a document that holds
/// operations and no tree. The frontiers, the pending operations, the
/// roots of the state and the encoded bytes stay as they were.
#[test]
fn each_tree_reader_leaves_a_document_with_no_tree_as_it_was() {
    for (name, read) in TREE_READERS {
        let document = annotations_alone();
        let roots = Roots::watch(&document);
        document::annots(&document)
            .insert("pending", 2)
            .expect("the map takes a value");
        let frontiers = document.state_frontiers();
        let pending = document.get_pending_txn_len();
        read(&document, &roots);
        assert_eq!(document.state_frontiers(), frontiers, "{name}");
        assert_eq!(document.get_pending_txn_len(), pending, "{name}");

        let settled = annotations_alone();
        let roots = Roots::watch(&settled);
        let names = root_names(&settled);
        let snapshot = settled.export(ExportMode::Snapshot).expect("a snapshot");
        read(&settled, &roots);
        assert_eq!(root_names(&settled), names, "{name}");
        assert_eq!(
            settled.export(ExportMode::Snapshot).ok(),
            Some(snapshot),
            "{name}"
        );
    }
}

/// A document a peer seeded and wrote to, imported into a watched copy:
/// the tree and `meta`, and no operation in `annots` or `styles`.
fn text_alone() -> (LoroDoc, Roots) {
    let author = LoroDoc::new();
    let paragraph = document::seed(&author).expect("the scaffolding");
    let _ = document::get_block_text(&author, &paragraph).insert(0, "one two");
    author.commit();
    let reader = LoroDoc::new();
    let roots = Roots::watch(&reader);
    reader
        .import(
            &author
                .export(ExportMode::all_updates())
                .expect("the updates"),
        )
        .expect("the import");
    (reader, roots)
}

/// Every reader that opens `annots` or `styles`, once each.
fn read_annotations(document: &LoroDoc, roots: &Roots) {
    assert!(document::annots_read(document, roots).is_none());
    assert!(document::root_map_read(document, roots, Root::Styles).is_none());
    let note = Id::<Footnote>::mint();
    assert!(crate::logic::document::note::entry(document, roots, &note).is_none());
    assert!(crate::logic::document::note::block(document, roots, &note).is_none());
    assert!(crate::logic::document::note::body(document, roots, &note).is_none());
    assert!(crate::logic::document::note::all(document, roots).is_empty());
    assert!(crate::logic::document::note::ordinals(document, roots).is_empty());
    assert!(crate::logic::document::note::entries(document, roots).is_empty());
    let thread = Id::<Comment>::mint();
    assert!(crate::logic::document::comment::entry(document, roots, &thread).is_none());
    assert!(crate::logic::document::comment::all(document, roots).is_empty());
    assert!(
        crate::logic::document::comment::threads(document, roots, &binder(document)).is_empty()
    );
    let suggestion = Id::<Suggestion>::mint();
    assert!(crate::logic::document::suggest::entry(document, roots, &suggestion).is_none());
    assert!(
        crate::logic::document::suggest::pending(document, roots, &binder(document)).is_empty()
    );
}

/// `PROSE-142`: a read of the annotations and the styles of a document
/// that holds neither root attaches neither. The frontiers, the pending
/// operations, the roots of the state and the encoded bytes stay as they
/// were.
#[test]
fn a_read_of_a_document_with_no_annotations_attaches_no_root() {
    let (document, roots) = text_alone();
    assert!(roots.holds(Root::Blocks));
    assert!(!roots.holds(Root::Annots));
    assert!(!roots.holds(Root::Styles));
    // A write still in its transaction: the reads must leave it there.
    document::root_map(&document, Root::Meta)
        .insert("pending", 2)
        .expect("the map takes a value");
    let frontiers = document.state_frontiers();
    let pending = document.get_pending_txn_len();
    assert!(pending > 0, "one write waits in the transaction");
    read_annotations(&document, &roots);
    assert_eq!(document.state_frontiers(), frontiers);
    assert_eq!(document.get_pending_txn_len(), pending);

    // The export commits, so the bytes are compared on a second copy
    // with nothing pending.
    let (settled, roots) = text_alone();
    let names = root_names(&settled);
    let snapshot = settled.export(ExportMode::Snapshot).expect("a snapshot");
    let updates = settled
        .export(ExportMode::all_updates())
        .expect("the updates");
    read_annotations(&settled, &roots);
    assert_eq!(root_names(&settled), names);
    assert!(!names.iter().any(|name| name == Root::Annots.as_str()));
    assert!(!names.iter().any(|name| name == Root::Styles.as_str()));
    assert_eq!(settled.export(ExportMode::Snapshot).ok(), Some(snapshot));
    assert_eq!(
        settled.export(ExportMode::all_updates()).ok(),
        Some(updates)
    );
}

/// `PROSE-142`: once an operation reaches `annots`, its readers open it,
/// and the tree's name under another kind never reads as a map root.
#[test]
fn a_written_annotation_reads_through_the_roots() {
    let document = annotations_alone();
    let roots = Roots::watch(&document);
    assert!(roots.holds(Root::Annots));
    let annots = document::annots_read(&document, &roots).expect("the dictionary");
    assert_eq!(annots.len(), 1);
    let (text, roots) = text_alone();
    assert!(roots.holds(Root::Blocks));
    assert!(document::root_map_read(&text, &roots, Root::Blocks).is_none());
}

/// `PROSE-142`: the set follows an import that adds the tree and `meta`,
/// and a local commit that adds them. A map a peer wrote under the name
/// of the tree is not the tree.
#[test]
fn the_roots_follow_an_import_that_adds_the_tree() {
    let reader = annotations_alone();
    let roots = Roots::watch(&reader);

    let rival = LoroDoc::new();
    rival
        .get_map(Root::Blocks.as_str())
        .insert("forged", 1)
        .expect("the map takes a value");
    rival.commit();
    reader
        .import(
            &rival
                .export(ExportMode::all_updates())
                .expect("the updates"),
        )
        .expect("the import");
    assert!(!roots.holds(Root::Blocks), "a map is not the tree");
    assert!(document::blocks_read(&reader, &roots).is_none());

    let author = LoroDoc::new();
    let paragraph = document::seed(&author).expect("the scaffolding");
    let _ = document::get_block_text(&author, &paragraph).insert(0, "one two");
    author.commit();
    reader
        .import(
            &author
                .export(ExportMode::all_updates())
                .expect("the updates"),
        )
        .expect("the import");
    assert!(roots.holds(Root::Blocks));
    assert!(roots.holds(Root::Meta));
    assert!(document::blocks_read(&reader, &roots).is_some());
    let count = crate::logic::document::count::compute_word_count(&reader, &roots);
    assert_eq!(count.words.get(), 2);

    let local = annotations_alone();
    let roots = Roots::watch(&local);
    let _ = document::seed(&local).expect("the scaffolding");
    assert!(!roots.holds(Root::Blocks), "no commit yet");
    local.commit();
    assert!(roots.holds(Root::Blocks));
    assert!(roots.holds(Root::Meta));
}

/// A snapshot imported into a watched document names its roots too.
#[test]
fn the_roots_follow_a_snapshot_import() {
    let author = LoroDoc::new();
    let _ = document::seed(&author).expect("the scaffolding");
    author.commit();
    let reader = LoroDoc::new();
    let roots = Roots::watch(&reader);
    reader
        .import(&author.export(ExportMode::Snapshot).expect("a snapshot"))
        .expect("the import");
    assert!(roots.holds(Root::Blocks));
    assert!(roots.holds(Root::Meta));
}
