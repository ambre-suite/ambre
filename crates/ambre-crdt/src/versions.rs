//! The versions a document keeps, each one a marker over its history
//! (`ambre-spec-versions.md section 3`).
//!
//! A version holds a time, a kind, an optional name and the frontier the
//! history had. It holds no copy: the document of that moment is read out of
//! the operations every client has. The list is a root map of the document,
//! so it merges and travels as any other content does.
//!
//! A peer writes the list, so each entry is read with care. One that lacks a
//! part, or holds another type in its place, is not listed.

use ambre_core::crdt::{CommitOrigin, CrdtName as _, FoundationRoot};
use ambre_core::id::{self, Id};
use ambre_core::{
    Authored, DisplayName, DocVersion, DocVersionKind, DocVersionName, FrontierBytes, Instant, Ms,
    Payload, SnapshotBytes, StoredAsI64 as _, TimeSpan, Validated, cut_display_name_to_fit,
    cut_doc_version_name_to_fit,
};
use loro::{
    Container, EncodedBlobMode, Frontiers, LoroDoc, LoroMap, LoroResult, LoroValue,
    ValueOrContainer,
};

use crate::Fields;
use crate::authored::Binder;

ambre_core::crdt_names! {
    /// The keys of one version.
    pub enum VersionKey: FieldKey {
        /// When it was marked, by the clock of its author, in milliseconds.
        At = "at",
        /// Why it was marked, a [`DocVersionKind`] code.
        Kind = "kind",
        /// The frontier it names, in the encoding of the CRDT engine.
        Frontier = "frontier",
        /// The name a member gave it.
        Name = "name",
        /// The name its author showed then, a claim a reader binds to the
        /// session that wrote the entry.
        Author = "author",
        /// Present once a member took it off the list. The entry stays, so
        /// putting it back keeps its author.
        Gone = "gone",
    }
}

/// The work an automatic version covers (`ambre-spec-budgets.md section 6`).
pub const AUTOMATIC_EVERY: TimeSpan<Ms> = TimeSpan::new(60 * 60 * 1_000);

/// The list of versions of `doc`.
fn list(doc: &LoroDoc) -> LoroMap {
    doc.get_map(FoundationRoot::Versions.as_str())
}

/// The entry of `id`, deleted or not.
fn entry(doc: &LoroDoc, id: &Id<id::DocVersion>) -> Option<Fields<VersionKey>> {
    match list(doc).get(&id.to_string()) {
        Some(ValueOrContainer::Container(Container::Map(entry))) => Some(Fields::new(entry)),
        _ => None,
    }
}

/// The integer `entry` holds under `key`.
fn number(entry: &Fields<VersionKey>, key: VersionKey) -> Option<i64> {
    match entry.value(key)? {
        LoroValue::I64(number) => Some(number),
        _ => None,
    }
}

/// Commit what a call wrote in the list, under the origin no undo takes back.
fn commit(doc: &LoroDoc) {
    doc.set_next_commit_origin(CommitOrigin::Version.as_str());
    doc.commit();
}

/// What a member marks as a version.
#[derive(Debug, Clone, Copy)]
pub struct Marked<'a> {
    /// Why.
    pub kind: DocVersionKind,
    /// When, by the clock of this device.
    pub at: Instant<Authored>,
    /// The point of the history it names.
    pub frontier: &'a Frontiers,
    /// The name the member gave it.
    pub name: Option<&'a Validated<DocVersionName>>,
    /// The name the member shows to the others.
    pub author: Option<&'a Validated<DisplayName>>,
}

/// Write `marked` in the list, and commit. The caller committed its own
/// writes before.
///
/// # Errors
/// Loro's refusal of a write.
pub fn mark(doc: &LoroDoc, marked: &Marked<'_>) -> LoroResult<Id<id::DocVersion>> {
    let id = Id::<id::DocVersion>::mint();
    let entry = list(doc).insert_container(&id.to_string(), LoroMap::new())?;
    let entry = Fields::<VersionKey>::new(entry);
    entry.insert(VersionKey::At, marked.at.to_i64_saturating())?;
    entry.insert(VersionKey::Kind, marked.kind.code())?;
    entry.insert(VersionKey::Frontier, marked.frontier.encode())?;
    if let Some(name) = marked.name {
        entry.insert(VersionKey::Name, name.as_str())?;
    }
    if let Some(author) = marked.author {
        entry.insert(VersionKey::Author, author.as_str())?;
    }
    commit(doc);
    Ok(id)
}

/// Give the version `id` a name, and commit. An unknown one is left alone.
///
/// # Errors
/// Loro's refusal of the write.
pub fn rename(
    doc: &LoroDoc,
    id: &Id<id::DocVersion>,
    name: &Validated<DocVersionName>,
) -> LoroResult<()> {
    if let Some(entry) = entry(doc, id) {
        entry.insert(VersionKey::Name, name.as_str())?;
        commit(doc);
    }
    Ok(())
}

/// Take the version `id` off the list, and commit. The history keeps what it
/// names, so this erases no content (`VERSION-010`).
///
/// # Errors
/// Loro's refusal of the write.
pub fn delete(doc: &LoroDoc, id: &Id<id::DocVersion>) -> LoroResult<()> {
    if let Some(entry) = entry(doc, id) {
        entry.insert(VersionKey::Gone, true)?;
        commit(doc);
    }
    Ok(())
}

/// Put the version `id` back in the list, and commit.
///
/// # Errors
/// Loro's refusal of the write.
pub fn put_back(doc: &LoroDoc, id: &Id<id::DocVersion>) -> LoroResult<()> {
    if let Some(entry) = entry(doc, id)
        && entry.contains(VersionKey::Gone)
    {
        entry.delete(VersionKey::Gone)?;
        commit(doc);
    }
    Ok(())
}

/// Whether `snapshot` carries its history from the first operation. A version
/// is a point of that history, so a document takes no snapshot that lost the
/// start of it (`VERSION-002`). Bytes the engine cannot read are not this
/// check's to name.
#[must_use]
pub fn is_whole(snapshot: &Payload<SnapshotBytes>) -> bool {
    LoroDoc::decode_import_blob_meta(snapshot.as_bytes(), false)
        .map_or(true, |meta| meta.mode != EncodedBlobMode::ShallowSnapshot)
}

/// The frontier the version `id` names, `None` for one the list does not hold.
#[must_use]
pub fn frontier_of(doc: &LoroDoc, id: &Id<id::DocVersion>) -> Option<Payload<FrontierBytes>> {
    match entry(doc, id)?.value(VersionKey::Frontier)? {
        LoroValue::Binary(bytes) => Some(Payload::new(bytes.to_vec())),
        _ => None,
    }
}

/// Every version a reader lists, the newest first.
///
/// Two members who work at once may each mark an automatic version. Both
/// entries stay in the document. The reader shows one per
/// [`AUTOMATIC_EVERY`], and every device chooses the same one
/// (`VERSION-003`). One that has a name is always shown.
#[must_use]
pub fn all(doc: &LoroDoc, binder: &Binder<'_>) -> Vec<DocVersion> {
    let entries = list(doc);
    let mut versions: Vec<DocVersion> = entries
        .keys()
        .filter_map(|key| {
            let id = Id::<id::DocVersion>::parse_str(&key).ok()?;
            let entry = entry(doc, &id)?;
            read(id, &entry, binder)
        })
        .collect();
    versions.sort_by(|a, b| {
        a.at.cmp(&b.at)
            .then_with(|| a.id.as_bytes().cmp(b.id.as_bytes()))
    });
    let mut last: Option<Instant<Authored>> = None;
    versions.retain(|version| {
        if version.kind != DocVersionKind::Automatic {
            return true;
        }
        let near = last.is_some_and(|last| version.at.since(last) < AUTOMATIC_EVERY);
        if !near {
            last = Some(version.at);
        }
        !near || version.name.is_some()
    });
    versions.reverse();
    versions
}

/// The version `entry` holds, `None` for a deleted one and for one a peer
/// wrote wrong.
fn read(
    id: Id<id::DocVersion>,
    entry: &Fields<VersionKey>,
    binder: &Binder<'_>,
) -> Option<DocVersion> {
    if entry.contains(VersionKey::Gone)
        || !matches!(
            entry.value(VersionKey::Frontier),
            Some(LoroValue::Binary(_))
        )
    {
        return None;
    }
    let name = match entry.value(VersionKey::Name) {
        Some(LoroValue::String(name)) => cut_doc_version_name_to_fit(&name),
        _ => None,
    };
    let by = binder.author(entry, &[VersionKey::Author]);
    let author = match entry.value(VersionKey::Author) {
        Some(LoroValue::String(author)) if by.is_some() => cut_display_name_to_fit(&author),
        _ => None,
    };
    Some(DocVersion {
        at: Instant::<Authored>::from_i64(number(entry, VersionKey::At)?),
        kind: DocVersionKind::from_code(number(entry, VersionKey::Kind)?)?,
        name,
        by,
        author,
        id,
    })
}

/// When the next change marks an automatic version: `now`, or the instant at
/// which no version stands within [`AUTOMATIC_EVERY`] of it, before or after.
///
/// A deleted one counts. So a member who deletes the last version sees none
/// come back at the next key. A clock that runs ahead delays the next one by
/// an hour at most.
#[must_use]
pub fn automatic_due(doc: &LoroDoc, now: Instant<Authored>) -> Instant<Authored> {
    let entries = list(doc);
    entries.keys().fold(now, |due, key| {
        let Some(ValueOrContainer::Container(Container::Map(entry))) = entries.get(&key) else {
            return due;
        };
        let at = number(&Fields::new(entry), VersionKey::At).map(Instant::<Authored>::from_i64);
        match at {
            Some(at) if now.since(at).max(at.since(now)) < AUTOMATIC_EVERY => {
                due.max(at.plus(AUTOMATIC_EVERY))
            }
            _ => due,
        }
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "versions_tests.rs"]
mod tests;
