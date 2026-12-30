//! The versions of an open document (`ambre-spec-versions.md section 4`): the
//! list, the automatic marks, the version a member opens, and the restore.
//!
//! An open version is a document of its own in the registry, under an identity
//! no other thread knows. Its caller is a viewer of it, so the role gate
//! refuses each write. It has no session, so nothing of it is sent or saved.
//! It goes when its view closes.

use super::*;
use crate::converter_thread::{Job, JobOwner, Work};
use ambre_bus::{VersionAnswer, VersionFailure, VersionList, VersionRequest};
use ambre_convert::{Conversion, ConvertError, Converted};
use ambre_core::id::{self};
use ambre_core::{Authored, DeltaBytes, DocVersion, DocVersionKind, Payload};
use ambre_crdt::versions::{self, Marked};
use loro::{Frontiers, LoroResult};

/// What this thread holds of the versions of one open document.
#[derive(Default)]
pub(super) struct Versions {
    /// The list the page last heard of, `None` while it shows none.
    told: Option<Vec<DocVersion>>,
    /// The version the page reads, from the ask to the close.
    open: Option<Opening>,
    /// The last restore of this session, which one press takes back.
    restored: Option<LastRestore>,
    /// No automatic version is due before this instant, so an edit does not
    /// read the list each time.
    settled_until: Option<Instant<Authored>>,
}

/// The version a member reads.
struct Opening {
    version: Id<id::DocVersion>,
    /// The job that reads it, until it answers.
    ticket: Option<Seq<Request>>,
    /// The entry of the registry that holds it, once it is read.
    view: Option<Id<Document>>,
}

/// A restore of this session.
struct LastRestore {
    /// The version that marks what it replaced.
    before: Id<id::DocVersion>,
    /// The operations of this session once it was written. One more is an
    /// edit made since.
    written: i32,
}

/// The clock that dates a version.
#[derive(Debug, Clone, Copy)]
pub(super) enum WallClock {
    /// No clock: nothing is marked by itself. A state built outside [`run`]
    /// reads none.
    Unread,
    /// The clock of the device, which [`run`] reads.
    Live,
    /// A simulated instant, which a test sets.
    #[cfg(test)]
    At(Instant<Authored>),
}

/// How long an answer that no automatic version is due stands. A burst of
/// letters then reads the list once.
const SETTLED: ambre_core::TimeSpan<ambre_core::Ms> = ambre_core::TimeSpan::new(60 * 1_000);

impl WallClock {
    /// The instant now, or `None` with no clock.
    fn now(self) -> Option<Instant<Authored>> {
        match self {
            Self::Unread => None,
            Self::Live => Some(wall()),
            #[cfg(test)]
            Self::At(now) => Some(now),
        }
    }
}

/// The date of the browser, in milliseconds.
#[cfg(target_arch = "wasm32")]
fn wall() -> Instant<Authored> {
    Instant::<Authored>::new(js_sys::Date::now() as u64)
}

/// The date of the host, in milliseconds.
#[cfg(not(target_arch = "wasm32"))]
fn wall() -> Instant<Authored> {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let ms = since.map_or(0, |since| since.as_millis());
    Instant::<Authored>::new(u64::try_from(ms).unwrap_or(u64::MAX))
}

/// The point of the history `delta` was written over: what the document held
/// just before its first operation.
fn before(doc: &loro::LoroDoc, delta: &Payload<DeltaBytes>) -> Option<Frontiers> {
    let meta = loro::LoroDoc::decode_import_blob_meta(delta.as_bytes(), false).ok()?;
    let peer = doc.peer_id();
    let start = meta.partial_start_vv.get(&peer).copied().unwrap_or(0);
    let first = loro::ID::new(peer, start);
    let change = doc.get_change(first)?;
    // The engine folds an operation into the change before it when nothing
    // else came between them.
    Some(if change.id == first {
        change.deps
    } else {
        Frontiers::from(loro::ID::new(peer, start.checked_sub(1)?))
    })
}

impl LogicState {
    /// The document whose key seals what `document_id` shows: itself, or the
    /// one an open version was read from.
    pub(crate) fn home_of(&self, document_id: Id<Document>) -> Id<Document> {
        self.docs
            .get(&document_id)
            .and_then(|doc| doc.version_of)
            .unwrap_or(document_id)
    }

    /// Whether `document_id` is an open version, which no thread but this one
    /// knows.
    pub(crate) fn is_version(&self, document_id: Id<Document>) -> bool {
        self.home_of(document_id) != document_id
    }

    /// Run `command` of the page on the versions of `document_id`.
    pub(crate) fn version_command(&mut self, document_id: Id<Document>, command: VersionRequest) {
        match command {
            VersionRequest::Watch(list) => {
                if let Some(doc) = self.docs.get_mut(&document_id) {
                    doc.versions.told = (list == VersionList::Shown).then(Vec::new);
                }
                if list == VersionList::Shown {
                    self.list_versions(document_id);
                }
            }
            VersionRequest::Save { name } => {
                let Some(now) = self.wall.now() else {
                    return;
                };
                self.write_versions(document_id, |doc, author| {
                    let marked = Marked {
                        kind: DocVersionKind::Saved,
                        at: now,
                        frontier: &doc.state_frontiers(),
                        name: Some(&name),
                        author,
                    };
                    versions::mark(doc, &marked)
                });
            }
            VersionRequest::Rename { version, name } => {
                self.write_versions(document_id, |doc, _| versions::rename(doc, &version, &name));
            }
            VersionRequest::Delete { version } => {
                self.write_versions(document_id, |doc, _| versions::delete(doc, &version));
            }
            VersionRequest::PutBack { version } => {
                self.write_versions(document_id, |doc, _| versions::put_back(doc, &version));
            }
            VersionRequest::Open { version } => self.open_version(document_id, version),
            VersionRequest::Show => {
                if let Some(view) = self.version_view(document_id) {
                    self.show_afresh(view);
                }
            }
            VersionRequest::Close => {
                self.drop_version(document_id);
                self.show_afresh(document_id);
            }
            VersionRequest::Restore => {
                let outcome = self.restore_version(document_id);
                self.tell_versions(document_id, VersionAnswer::Restored(outcome));
            }
            VersionRequest::UndoRestore => self.undo_restore(document_id),
        }
    }

    fn tell_versions(&self, document_id: Id<Document>, event: VersionAnswer) {
        self.send_to_ui(UiEvent::Versions { document_id, event });
    }

    /// Hand the page the list of versions of `document_id` where it changed.
    /// A page that shows none hears of none.
    pub(crate) fn list_versions(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let Some(told) = &mut doc.versions.told else {
            return;
        };
        let listed = doc.state.versions();
        // The first list is told though it is empty: the page waits for it.
        if *told == listed && !listed.is_empty() {
            return;
        }
        told.clone_from(&listed);
        self.tell_versions(document_id, VersionAnswer::Listed(listed));
    }

    /// Whether this session may write in the list of `document_id` now.
    fn marks(&self, document_id: Id<Document>) -> bool {
        !self.edits_paused()
            && self
                .docs
                .get(&document_id)
                .is_some_and(|doc| doc.edits() == Edits::Taken && doc.identity.is_some())
    }

    /// Run `write` over the list of versions of `document_id`, then send and
    /// save what it wrote. `None` when this session may not write, or when the
    /// CRDT engine refused.
    fn write_versions<T>(
        &mut self,
        document_id: Id<Document>,
        write: impl FnOnce(
            &loro::LoroDoc,
            Option<&ambre_core::Validated<ambre_core::DisplayName>>,
        ) -> LoroResult<T>,
    ) -> Option<T> {
        if !self.marks(document_id) {
            tracing::warn!("Logic: doc {document_id} takes no change of its versions now");
            return None;
        }
        let author = self.my_display_name.clone();
        let doc = self.docs.get_mut(&document_id)?;
        let (written, delta) = doc
            .state
            .write_versions(|crdt| write(crdt, author.as_ref()));
        if let Some(delta) = delta {
            self.owe_delta(document_id, delta.clone());
            self.owe_send(document_id, delta);
        }
        self.list_versions(document_id);
        written
            .inspect_err(|e| tracing::error!("Logic: a version was refused by the engine: {e}"))
            .ok()
    }

    /// This session just wrote `delta` in `document_id`. The first change after
    /// an hour with no version marks what stood before it (`VERSION-003`).
    pub(crate) fn mark_automatic(
        &mut self,
        document_id: Id<Document>,
        delta: &Payload<DeltaBytes>,
    ) {
        let Some(now) = self.wall.now() else {
            return;
        };
        if !self.marks(document_id) {
            return;
        }
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        if doc.versions.settled_until.is_some_and(|until| now < until) {
            return;
        }
        let crdt = doc.state.crdt();
        let due = versions::automatic_due(crdt, now);
        let frontier = (due <= now).then(|| before(crdt, delta)).flatten();
        // Another member may mark one meanwhile, so the answer stands a while.
        doc.versions.settled_until = Some(if due <= now {
            now.plus(SETTLED)
        } else {
            due.min(now.plus(SETTLED))
        });
        let Some(frontier) = frontier else {
            return;
        };
        self.write_versions(document_id, |doc, author| {
            let marked = Marked {
                kind: DocVersionKind::Automatic,
                at: now,
                frontier: &frontier,
                name: None,
                author,
            };
            versions::mark(doc, &marked)
        });
    }

    /// The registry entry of the version the page reads.
    fn version_view(&self, document_id: Id<Document>) -> Option<Id<Document>> {
        self.docs.get(&document_id)?.versions.open.as_ref()?.view
    }

    /// Ask the converter thread for `document_id` as it stood at `version`.
    fn open_version(&mut self, document_id: Id<Document>, version: Id<id::DocVersion>) {
        self.drop_version(document_id);
        // A running import is no state a member saw.
        self.settle_import(document_id);
        let refused = VersionAnswer::Opened {
            version,
            outcome: Err(VersionFailure::Unreadable),
        };
        if self.standing(document_id) != Standing::Readable {
            return self.tell_versions(document_id, refused);
        }
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let Some(frontier) = versions::frontier_of(doc.state.crdt(), &version) else {
            return self.tell_versions(document_id, refused);
        };
        let ticket = ambre_bus::next_request();
        doc.versions.open = Some(Opening {
            version,
            ticket: Some(ticket),
            view: None,
        });
        let snapshot = doc.state.export_snapshot();
        self.offload(Job {
            ticket,
            owner: JobOwner::Version(document_id),
            work: Work::Convert(Conversion::ReadVersion { snapshot, frontier }),
        });
    }

    /// The converter thread answers the job `ticket`, which reads a version of
    /// `document_id`. One the member left meanwhile is dropped.
    pub(crate) fn answer_version(
        &mut self,
        document_id: Id<Document>,
        ticket: Seq<Request>,
        answer: Result<Converted, ConvertError>,
    ) {
        let Some(opening) = self
            .docs
            .get_mut(&document_id)
            .and_then(|doc| doc.versions.open.as_mut())
            .filter(|opening| opening.ticket == Some(ticket))
        else {
            return;
        };
        opening.ticket = None;
        let version = opening.version;
        let outcome = match answer {
            Ok(Converted::Version(payload)) => self.hold_version(document_id, &payload),
            Ok(_) => Err(VersionFailure::Unreadable),
            Err(error) => {
                tracing::warn!("Logic: a version of doc {document_id} was not read: {error}");
                Err(match error {
                    ConvertError::Absent => VersionFailure::NotFetched,
                    ConvertError::Stopped(_) => VersionFailure::Stopped,
                    _ => VersionFailure::Unreadable,
                })
            }
        };
        if let Some(doc) = self.docs.get_mut(&document_id) {
            doc.versions.open = outcome.ok().map(|view| Opening {
                version,
                ticket: None,
                view: Some(view),
            });
        }
        self.tell_versions(document_id, VersionAnswer::Opened { version, outcome });
    }

    /// Put the state `payload` holds in the registry, as a version of
    /// `document_id`, and answer the identity it takes there.
    fn hold_version(
        &mut self,
        document_id: Id<Document>,
        payload: &Payload<ambre_core::SnapshotBytes>,
    ) -> Result<Id<Document>, VersionFailure> {
        let source = self.docs.get(&document_id).ok_or(VersionFailure::Refused)?;
        let mut state = DocState::over(source.state.doc_type(), payload).map_err(|error| {
            tracing::warn!("Logic: a version of doc {document_id} is not read: {error}");
            VersionFailure::Unreadable
        })?;
        // A comment and a suggestion read their author through the signers,
        // which no state of the document carries.
        for (peer, user, nonce) in source.state.signers().entries() {
            state.admit_signer_of(peer, user, nonce);
        }
        let own = ambre_core::PeerId::new(source.state.crdt().peer_id());
        state.admit_signer_of(own, self.my_user_id, FixedBytes::from_array([0; 16]));
        self.seed_state(&mut state, document_id);
        let view = Id::<Document>::mint();
        let mut doc = LiveDoc::new(state);
        doc.role = Role::Viewer;
        doc.ready = Readiness::Ready;
        doc.version_of = Some(document_id);
        self.docs.insert(view, doc);
        Ok(view)
    }

    /// Drop the version of `document_id` the page reads. A copy that has yet
    /// to read it lets it go later.
    pub(crate) fn drop_version(&mut self, document_id: Id<Document>) {
        let open = self
            .docs
            .get_mut(&document_id)
            .and_then(|doc| doc.versions.open.take());
        if let Some(view) = open.and_then(|open| open.view)
            && !self.duplicate_reads(view)
        {
            self.forget_version(view);
        }
    }

    /// Let the open version `view` go. Nothing of it was sent or saved, so
    /// nothing else hears of it.
    pub(crate) fn forget_version(&mut self, view: Id<Document>) {
        self.docs.remove(&view);
        self.owed.remove(&view);
        self.rest_routes.retain(|_, held| *held != view);
        self.forget_pending_seals(Some(view));
    }

    /// Hand the canvas all it draws of `document_id`, which it showed nothing
    /// of a moment ago.
    fn show_afresh(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        for event in doc.state.shown_afresh() {
            self.send_to_ui(UiEvent::Viewport { document_id, event });
        }
        self.owe_layout(document_id);
    }

    /// Write back what the open version of `document_id` shows, after a mark
    /// over what stands now (`VERSION-008`).
    fn restore_version(&mut self, document_id: Id<Document>) -> Result<(), VersionFailure> {
        if !self.marks(document_id) {
            return Err(VersionFailure::Refused);
        }
        let (Some(view), Some(now)) = (self.version_view(document_id), self.wall.now()) else {
            return Err(VersionFailure::Refused);
        };
        self.settle_import(document_id);
        let before = self
            .write_versions(document_id, |doc, author| {
                let marked = Marked {
                    kind: DocVersionKind::BeforeRestore,
                    at: now,
                    frontier: &doc.state_frontiers(),
                    name: None,
                    author,
                };
                versions::mark(doc, &marked)
            })
            .ok_or(VersionFailure::Refused)?;
        // The two states are in one registry, so the version leaves it for
        // the time of the write.
        let version = self.docs.remove(&view).ok_or(VersionFailure::Refused)?;
        let written = self
            .docs
            .get_mut(&document_id)
            .map(|doc| doc.state.restore(&version.state));
        self.docs.insert(view, version);
        let Some((answer, written)) = written else {
            return Err(VersionFailure::Refused);
        };
        self.dispatch_restored(document_id, answer);
        if let Err(error) = written {
            tracing::error!("Logic: the restore of doc {document_id} was refused: {error}");
            // Nothing was replaced, so nothing is listed.
            self.write_versions(document_id, |doc, _| versions::delete(doc, &before));
            return Err(VersionFailure::Unreadable);
        }
        if let Some(doc) = self.docs.get_mut(&document_id) {
            doc.versions.restored = Some(LastRestore {
                before,
                written: doc.own_end(),
            });
        }
        Ok(())
    }

    /// Fan out what a restore changed, as the answer of a command.
    fn dispatch_restored(&mut self, document_id: Id<Document>, answer: doc_state::Restored) {
        match answer {
            doc_state::Restored::Trame(outcome) => {
                self.dispatch_trame_outcome(document_id, outcome);
            }
            doc_state::Restored::Toile(outcome) => {
                self.dispatch_toile_outcome(document_id, outcome);
            }
            doc_state::Restored::Prose(outcome) => {
                self.dispatch_outcome(
                    document_id,
                    outcome.display.into_iter().map(AppEvent::Prose).collect(),
                    outcome.update,
                    outcome.ephemeral,
                    Vec::new(),
                );
                self.owe_layout(document_id);
            }
        }
    }

    /// Take the last restore back, and the version that marked what it
    /// replaced (`VERSION-011`). An edit made since is not undone in its
    /// place: the version is still in the list.
    fn undo_restore(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let Some(last) = doc.versions.restored.take() else {
            return;
        };
        if doc.own_end() != last.written {
            tracing::debug!("Logic: an edit of doc {document_id} followed its restore");
            return;
        }
        let command = doc.state.undo_command();
        self.handle_app_command(document_id, command);
        self.write_versions(document_id, |doc, _| versions::delete(doc, &last.before));
    }
}

impl LiveDoc {
    /// How many operations this session wrote in the document.
    fn own_end(&self) -> i32 {
        let crdt = self.state.crdt();
        crdt.oplog_vv().get(&crdt.peer_id()).copied().unwrap_or(0)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "versions_tests.rs"]
mod tests;
