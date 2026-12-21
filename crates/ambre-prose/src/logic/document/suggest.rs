//! What track changes reads off the document
//! (`features/ambre-spec-prose-track-changes.md`).
//!
//! A suggestion is an entry of `annots` naming its author. A mark of its own
//! key covers the text it proposes: `si:{id}` for an insertion, `sd:{id}` for
//! a deletion. With one key per suggestion, two suggestions over one character
//! never share a value. A span can carry an insertion and a deletion at once
//! (`PROSE-FEAT-258`). Nothing in this module writes.

use crate::message::DocChar;
use ambre_core::crdt::CrdtName;
use ambre_core::id::{self, Id, User};
use ambre_core::index::{Pos, Span};
use ambre_crdt::authored::Binder;
use loro::{Container, LoroDoc, LoroText, TreeID, ValueOrContainer};

use crate::logic::Roots;
use crate::logic::document;
use crate::logic::document::mark::MarkRoot;
use crate::logic::outcome::block_id;
use crate::message::MarkKey;
use crate::message::{Suggestion, SuggestionKind, SuggestionSpan};

/// The mark key of suggestion `id`.
#[must_use]
pub(crate) fn mark_key(kind: SuggestionKind, id: &Id<id::Suggestion>) -> MarkKey {
    let root = match kind {
        SuggestionKind::Insertion => MarkRoot::Insertion,
        SuggestionKind::Deletion => MarkRoot::Deletion,
    };
    MarkKey::new(format!("{}:{}", root.as_str(), id.to_hyphenated()))
}

/// The suggestion a mark key names, when it is one.
#[must_use]
pub(crate) fn of_key(key: &str) -> Option<(SuggestionKind, Id<id::Suggestion>)> {
    let (root, id) = key.split_once(':')?;
    let kind = match MarkRoot::parse(root)? {
        MarkRoot::Insertion => SuggestionKind::Insertion,
        MarkRoot::Deletion => SuggestionKind::Deletion,
        _ => return None,
    };
    Some((kind, Id::<id::Suggestion>::parse_str(id).ok()?))
}

/// The entry of suggestion `id`, when `annots` holds one of that kind.
#[must_use]
pub(crate) fn entry(
    document: &LoroDoc,
    roots: &Roots,
    id: &Id<id::Suggestion>,
) -> Option<document::Fields<document::AnnotKey>> {
    let annots = document::annots_read(document, roots)?;
    let Some(ValueOrContainer::Container(Container::Map(map))) = annots.get(&id.to_hyphenated())
    else {
        return None;
    };
    let map = document::Fields::new(map);
    (document::kind_of(&map) == Some(document::AnnotKind::Suggestion)).then_some(map)
}

/// The user an entry names as its author (`PROSE-FEAT-260`). Every write to
/// its author fields must resolve to that user (`PROSE-FEAT-359`,
/// `AUTHOR-039`). Another entry has no owner, so no delete reads it as one's
/// own.
#[must_use]
pub(crate) fn owner(
    entry: &document::Fields<document::AnnotKey>,
    binder: &Binder<'_>,
) -> Option<Id<User>> {
    let stored =
        Id::<User>::parse_str(&document::read_string(entry, document::AnnotKey::User)?).ok()?;
    let keys = [
        document::AnnotKey::Kind,
        document::AnnotKey::Author,
        document::AnnotKey::User,
    ];
    binder.author(entry, &keys).filter(|user| *user == stored)
}

/// The user an entry shows under, and whether a signer vouches for it. An
/// entry of the file this reader opened shows under the user it names,
/// marked as not verified, and stays no one's to delete (`AUTHOR-045`).
fn shown_owner(
    entry: &document::Fields<document::AnnotKey>,
    binder: &Binder<'_>,
) -> Option<(Id<User>, crate::message::AuthorStanding)> {
    let stored =
        Id::<User>::parse_str(&document::read_string(entry, document::AnnotKey::User)?).ok()?;
    let keys = [
        document::AnnotKey::Kind,
        document::AnnotKey::Author,
        document::AnnotKey::User,
    ];
    match binder.bound(entry, &keys) {
        ambre_crdt::authored::Bound::Verified(user) if user == stored => {
            Some((user, crate::message::AuthorStanding::Verified))
        }
        ambre_crdt::authored::Bound::Unverified => {
            Some((stored, crate::message::AuthorStanding::Unverified))
        }
        ambre_crdt::authored::Bound::Verified(_) | ambre_crdt::authored::Bound::Nobody => None,
    }
}

/// One run of text under the marks it carries, in its block's own offsets.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    pub start: Pos<DocChar>,
    pub end: Pos<DocChar>,
    /// Every suggestion mark on the run.
    pub marks: Vec<(SuggestionKind, Id<id::Suggestion>)>,
}

/// The runs of one block, clipped to `start..end`, each with the suggestion
/// marks it carries. A run with no suggestion mark is listed too, with none.
#[must_use]
pub(crate) fn runs(
    document: &LoroDoc,
    block: &TreeID,
    start: Pos<DocChar>,
    end: Pos<DocChar>,
) -> Vec<Run> {
    let mut out = Vec::new();
    let mut offset = Pos::<DocChar>::ZERO;
    for delta in document::get_block_text(document, block).to_delta() {
        let loro::TextDelta::Insert { insert, attributes } = delta else {
            continue;
        };
        let length = ambre_core::char_len(&insert).as_axis::<DocChar>();
        let run_end = offset + length;
        let (from, to) = (offset.max(start), run_end.min(end));
        if from < to {
            let mut marks: Vec<(SuggestionKind, Id<id::Suggestion>)> = attributes
                .iter()
                .flat_map(|attributes| attributes.keys())
                .filter_map(|key| of_key(key))
                .collect();
            // The engine keeps a run's marks in no stable order. Two
            // suggestions starting on one character are listed insertion
            // first, then by identity, alike on every peer.
            marks.sort_by_key(|(kind, id)| (*kind == SuggestionKind::Deletion, id.to_hyphenated()));
            out.push(Run {
                start: from,
                end: to,
                marks,
            });
        }
        offset = run_end;
    }
    out
}

/// Take every suggestion mark off `start..end` of `body`.
///
/// A character inserted between the ends of a mark takes that mark, whatever
/// its expansion. Typed text would then grow a suggestion its typist never
/// made (`PROSE-FEAT-266`). Only the inserted range is read, so a keystroke
/// pays for its own characters and not for the block.
pub(crate) fn strip_inherited(
    body: &LoroText,
    span: Span<DocChar>,
) -> Result<(), document::WriteError> {
    let (start, end) = (span.start.to_usize(), span.end.to_usize());
    let delta = body.slice_delta(start, end, loro::cursor::PosType::Unicode)?;
    let mut keys: Vec<String> = delta
        .iter()
        .filter_map(|run| match run {
            loro::TextDelta::Insert { attributes, .. } => attributes.as_ref(),
            _ => None,
        })
        .flat_map(|attributes| attributes.keys())
        .filter(|key| of_key(key).is_some())
        .cloned()
        .collect();
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        body.unmark(start..end, &key)?;
    }
    Ok(())
}

/// Every span of every suggestion in `blocks`, in the order given, adjacent
/// runs of one suggestion joined.
#[must_use]
#[expect(
    clippy::type_complexity,
    reason = "the axis argument of the index family lengthens a tuple shape that predates it"
)]
pub(crate) fn spans(
    document: &LoroDoc,
    blocks: &[TreeID],
) -> Vec<(
    Id<id::Suggestion>,
    SuggestionKind,
    TreeID,
    Pos<DocChar>,
    Pos<DocChar>,
)> {
    let mut out: Vec<(
        Id<id::Suggestion>,
        SuggestionKind,
        TreeID,
        Pos<DocChar>,
        Pos<DocChar>,
    )> = Vec::new();
    for block in blocks {
        for run in runs(document, block, Pos::<DocChar>::ZERO, Pos::<DocChar>::MAX) {
            for (kind, id) in run.marks {
                let joined = out
                    .iter_mut()
                    .rev()
                    .find(|(other, other_kind, at, _, end)| {
                        *other == id && *other_kind == kind && at == block && *end == run.start
                    });
                match joined {
                    Some(span) => span.4 = run.end,
                    None => out.push((id, kind, *block, run.start, run.end)),
                }
            }
        }
    }
    out
}

/// Every block a suggestion may sit in, in document order. The bands are left
/// out, since suggestion mode refuses to write there.
#[must_use]
pub(crate) fn text_blocks(document: &LoroDoc, roots: &Roots) -> Vec<TreeID> {
    // A document without the tree has no block, and the read attaches
    // nothing (`PROSE-142`).
    document::blocks_read(document, roots).map_or_else(Vec::new, |tree| document::flow(&tree))
}

/// Every pending suggestion: an entry with at least one live span, in the
/// order of its first span. Derived each time, never stored
/// (`PROSE-FEAT-261`).
#[must_use]
pub fn pending(document: &LoroDoc, roots: &Roots, binder: &Binder<'_>) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::new();
    for (id, kind, block, start, end) in spans(document, &text_blocks(document, roots)) {
        let span = SuggestionSpan {
            block_id: block_id(block),
            start,
            end,
        };
        if let Some(known) = out.iter_mut().find(|s| s.suggestion_id == id) {
            known.spans.push(span);
            continue;
        }
        let Some(entry) = entry(document, roots, &id) else {
            continue;
        };
        let Some((user_id, standing)) = shown_owner(&entry, binder) else {
            continue;
        };
        out.push(Suggestion {
            suggestion_id: id,
            kind,
            author: document::read_string(&entry, document::AnnotKey::Author).and_then(|name| {
                ambre_core::Validated::<ambre_core::DisplayName>::parse(&name).ok()
            }),
            user_id,
            standing,
            spans: vec![span],
        });
    }
    out
}
