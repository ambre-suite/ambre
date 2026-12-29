// ambre-app/src/trash.rs
// ============================================================================
// The trash and the copies as this page follows them
// (`ambre-spec-launcher.md` section 2, the trash; `ambre-spec-duplicate.md`).
//
// Plain state and plain functions: what the page asked, what the answer means
// and the words it shows. No view and no signal live here, so the host tests
// hold every rule. `home/trash.rs` draws the place, and the launcher applies
// each `Follow`.
// ============================================================================

use ambre_bus::{
    DocType, DocumentSummary, DuplicateFailure, Request, RestCommand, RestEvent, TrashAct,
    TrashState,
};
#[cfg(target_arch = "wasm32")]
use ambre_chrome::RaisedToast;
use ambre_core::id::{Document, Id};
use ambre_core::trash::TRASH_DELAY;
use ambre_core::{Count, Instant, Name, Octets, Relayed, Seq, UnixMs, Validated};
use ambre_logic::app::{LogicCommand, UiEvent};

use crate::limits::{self, Date, Days, DaysWords};

/// What a person asks of a document, or of the trash.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ask {
    /// Put the document in the trash of its owner.
    Delete {
        document_id: Id<Document>,
        name: Option<Validated<Name>>,
    },
    /// Read, restore or erase.
    Trash(TrashAct),
    /// Copy the document under `name`.
    Copy {
        source: Id<Document>,
        doc_type: DocType,
        name: Validated<Name>,
    },
}

impl Ask {
    /// Whether the press takes a row off the trash.
    fn changes_rows(&self) -> bool {
        matches!(
            self,
            Self::Trash(TrashAct::Restore(_) | TrashAct::Erase(_) | TrashAct::Empty)
        )
    }

    /// The command that asks it under `id`.
    pub(crate) fn command(&self, id: Seq<Request>) -> LogicCommand {
        let cmd = match self {
            Self::Delete { document_id, .. } => RestCommand::DeleteDocument {
                document_id: *document_id,
            },
            Self::Trash(act) => RestCommand::Trash(*act),
            Self::Copy {
                source,
                doc_type,
                name,
            } => {
                return LogicCommand::Duplicate {
                    id,
                    document_id: *source,
                    doc_type: *doc_type,
                    name: name.clone(),
                };
            }
        };
        LogicCommand::Rest { id, cmd }
    }
}

/// What the page does next about an event.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Follow {
    /// The document is in the trash: say so, and offer the undo.
    Deleted {
        document_id: Id<Document>,
        text: String,
    },
    /// The copy is whole: say so, and offer to open it.
    Copied {
        document_id: Id<Document>,
        doc_type: DocType,
        text: String,
    },
    /// The copy failed.
    NotCopied(String),
    /// Read the document list again, with the space the user holds.
    ListDocuments,
    /// Read the trash again.
    ListTrash,
}

/// What this page knows of the documents in the trash of the user.
#[derive(Clone, Debug, Default)]
pub(crate) enum Held {
    /// The relay has not answered yet.
    #[default]
    Unread,
    /// The relay did not answer, and no earlier answer stands.
    Failed,
    /// The documents the relay listed, the latest deleted first.
    Listed(Vec<DocumentSummary>),
}

/// The trash of the user as this page last read it, and what the page asked
/// and waits for.
#[derive(Clone, Debug, Default)]
pub(crate) struct Trash {
    held: Held,
    awaited: Vec<(Seq<Request>, Ask)>,
    /// The last request the rows follow: a press on a row, or the listing
    /// that gave them. A listing sent earlier decides nothing.
    follows: Seq<Request>,
    /// The toasts that offer to undo a delete, with the document of each.
    #[cfg(target_arch = "wasm32")]
    undos: Vec<(Id<Document>, RaisedToast)>,
}

impl Trash {
    /// `toast` offers to undo the delete of `document_id`.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn offers(&mut self, document_id: Id<Document>, toast: RaisedToast) {
        self.undos.push((document_id, toast));
    }

    /// The toasts whose undo `ask` leaves with nothing to do: its document
    /// goes out of the trash (`CHROME-684`).
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn spent(&mut self, ask: &Ask) -> Vec<RaisedToast> {
        let left = |id: &Id<Document>| match ask {
            Ask::Trash(TrashAct::Restore(gone) | TrashAct::Erase(gone)) => id == gone,
            Ask::Trash(TrashAct::Empty) => true,
            Ask::Trash(TrashAct::List) | Ask::Delete { .. } | Ask::Copy { .. } => false,
        };
        self.undos
            .extract_if(.., |(id, _)| left(id))
            .map(|(_, toast)| toast)
            .collect()
    }

    /// The page sent `ask` under `id`. The rows follow it at once
    /// (`CHROME-658`): a refusal reads the trash again.
    pub(crate) fn asked(&mut self, id: Seq<Request>, ask: Ask) {
        if let Held::Listed(docs) = &mut self.held {
            match &ask {
                Ask::Trash(TrashAct::Restore(gone) | TrashAct::Erase(gone)) => {
                    docs.retain(|d| d.document_id != *gone);
                }
                Ask::Trash(TrashAct::Empty) => docs.clear(),
                Ask::Trash(TrashAct::List) | Ask::Delete { .. } | Ask::Copy { .. } => {}
            }
        } else if ask == Ask::Trash(TrashAct::List) {
            self.held = Held::Unread;
        }
        if ask.changes_rows() {
            self.follows = id;
        }
        self.awaited.push((id, ask));
    }

    /// Whether a row shows no name, or the first listing may show one so
    /// (`CHROME-767`).
    fn lacks_names(&self) -> bool {
        match &self.held {
            Held::Listed(docs) => docs.iter().any(|doc| doc.name.is_none()),
            Held::Unread => self
                .awaited
                .iter()
                .any(|(_, ask)| *ask == Ask::Trash(TrashAct::List)),
            Held::Failed => false,
        }
    }

    /// Whether the listing `id` may miss a press on a row. The relay may have
    /// read its rows before that press reached it, so they decide nothing
    /// (`CHROME-710`). The answer of the press reads the trash again.
    fn overtaken(&self, id: Option<Seq<Request>>) -> bool {
        id.is_some_and(|id| id < self.follows)
            || self.awaited.iter().any(|(_, ask)| ask.changes_rows())
    }

    /// Whether `ev` answers a request of this page.
    pub(crate) fn awaits(&self, ev: &UiEvent) -> bool {
        let id = match ev {
            UiEvent::Rest { id, .. } | UiEvent::ApiError { id, .. } => *id,
            UiEvent::Duplicated { id, .. } => Some(*id),
            _ => None,
        };
        self.awaited.iter().any(|(held, _)| Some(*held) == id)
    }

    /// What `ev` calls for. An event of no concern to the trash or to a copy
    /// answers nothing and changes nothing.
    pub(crate) fn answer(&mut self, ev: &UiEvent) -> Vec<Follow> {
        match ev {
            UiEvent::DocumentTrash { .. } => vec![Follow::ListDocuments, Follow::ListTrash],
            UiEvent::Duplicated { id, outcome } => match (self.settle(Some(*id)), outcome) {
                (Some(Ask::Copy { doc_type, name, .. }), Ok(document_id)) => vec![
                    Follow::ListDocuments,
                    Follow::Copied {
                        document_id: *document_id,
                        doc_type,
                        text: ambre_chrome::commands::trf!("\"{}\" is ready.", name.as_str()),
                    },
                ],
                (_, Err(failure)) => vec![Follow::NotCopied(copy_failure(failure))],
                (_, Ok(_)) => vec![Follow::ListDocuments],
            },
            UiEvent::Rest { id, evt } => match evt {
                RestEvent::TrashList { documents } => {
                    self.settle(*id);
                    if !self.overtaken(*id) {
                        self.held = Held::Listed(documents.clone());
                        self.follows = id.unwrap_or(self.follows);
                    }
                    Vec::new()
                }
                // The document list is read again behind the logs this client
                // kept (`SYNC-336`), and a row read before them shows no name.
                RestEvent::DocumentList { .. } if self.lacks_names() => vec![Follow::ListTrash],
                RestEvent::TrashChanged => {
                    self.settle(*id);
                    vec![Follow::ListDocuments, Follow::ListTrash]
                }
                RestEvent::DocumentDeleted { document_id } => match self.settle(*id) {
                    Some(Ask::Delete { name, .. }) => vec![Follow::Deleted {
                        document_id: *document_id,
                        text: deleted_words(name.as_ref()),
                    }],
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            },
            UiEvent::ApiError { id, .. } => match self.settle(*id) {
                Some(Ask::Trash(TrashAct::List)) => {
                    if !matches!(self.held, Held::Listed(_)) {
                        self.held = Held::Failed;
                    }
                    Vec::new()
                }
                // The row left the screen with the press, so it comes back.
                Some(Ask::Trash(_)) => vec![Follow::ListTrash],
                Some(Ask::Delete { .. }) => vec![Follow::ListDocuments],
                Some(Ask::Copy { .. }) | None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// The request `id` waits no more.
    fn settle(&mut self, id: Option<Seq<Request>>) -> Option<Ask> {
        let at = self
            .awaited
            .iter()
            .position(|(held, _)| Some(*held) == id)?;
        Some(self.awaited.swap_remove(at).1)
    }

    pub(crate) fn held(&self) -> &Held {
        &self.held
    }

    /// The documents the relay last listed.
    pub(crate) fn docs(&self) -> &[DocumentSummary] {
        match &self.held {
            Held::Listed(docs) => docs,
            Held::Unread | Held::Failed => &[],
        }
    }

    /// The bytes the trash counts against the cap of the user. `None` on an
    /// instance that counts none.
    pub(crate) fn stored(&self) -> Option<Count<Octets>> {
        self.docs()
            .iter()
            .try_fold(Count::ZERO, |sum: Count<Octets>, doc| {
                Some(sum.plus(doc.trashed?.stored?))
            })
    }

    /// The words that refuse a command on the page of `document_id`: those of
    /// its card (`CHROME-685`). Before the listing that picks the card, they
    /// name the state alone.
    pub(crate) fn refusal(&self, document_id: Id<Document>, state: TrashState) -> &'static str {
        self.card(document_id, state)
            .map_or(ambre_chrome::commands::tr!("In the trash"), Card::head)
    }

    /// What the page of `document_id` says once the relay named its `state`.
    /// The trash of the user holds the document of an owner alone, so its
    /// listing tells an owner from a member (`CHROME-662`). `None` until that
    /// listing answered.
    pub(crate) fn card(&self, document_id: Id<Document>, state: TrashState) -> Option<Card> {
        if state == TrashState::Erased {
            return Some(Card::Erased);
        }
        let reads = |(_, ask): &(_, Ask)| *ask == Ask::Trash(TrashAct::List);
        if state == TrashState::Restored
            || matches!(self.held, Held::Unread)
            || self.awaited.iter().any(reads)
        {
            return None;
        }
        Some(
            match self.docs().iter().find(|d| d.document_id == document_id) {
                Some(doc) => Card::Mine(doc.expires_at.map(Date::of)),
                None => Card::Theirs,
            },
        )
    }
}

/// The card in place of an open document the relay took off the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Card {
    /// It waits in the trash of this user, erased on that day.
    Mine(Option<Date>),
    /// It waits in the trash of another owner.
    Theirs,
    /// The relay erased it.
    Erased,
}

impl Card {
    pub(crate) fn head(self) -> &'static str {
        match self {
            Self::Mine(_) => ambre_chrome::commands::tr!("This document is in your trash"),
            Self::Theirs => ambre_chrome::commands::tr!("The owner deleted this document"),
            Self::Erased => ambre_chrome::commands::tr!("This document was deleted"),
        }
    }

    pub(crate) fn body(self) -> String {
        match self {
            Self::Mine(until) => ambre_chrome::commands::trf!(
                "You can restore it whole until {}. Then the server erases it.",
                until.map(Date::long).unwrap_or_default()
            ),
            // The relay gives a member no date: it only says that the
            // document is in the trash.
            Self::Theirs => ambre_chrome::commands::trf!(
                "An owner can restore it for {} days. A change you made offline waits on this device, and is sent if the document comes back.",
                delay_days().get()
            ),
            Self::Erased => {
                ambre_chrome::commands::tr!("The server erased it. Nobody can restore it.")
                    .to_owned()
            }
        }
    }
}

/// The days a document waits in the trash.
pub(crate) fn delay_days() -> Count<Days> {
    limits::retention_days(TRASH_DELAY)
}

/// `"Budget" is in the trash.`
fn deleted_words(name: Option<&Validated<Name>>) -> String {
    match name.map(|n| n.as_str().trim()).filter(|n| !n.is_empty()) {
        Some(name) => ambre_chrome::commands::trf!("\"{}\" is in the trash.", name),
        None => ambre_chrome::commands::tr!("The document is in the trash.").to_owned(),
    }
}

/// Why a copy failed, and that nothing of it stays.
fn copy_failure(failure: &DuplicateFailure) -> String {
    match failure {
        DuplicateFailure::Relay(failure) => ambre_chrome::commands::trf!(
            "The document was not copied: {}.",
            ambre_chrome::commands::failure::api(failure)
        ),
        DuplicateFailure::StorageFull => {
            ambre_chrome::commands::tr!("The document was not copied: your storage is full.")
                .to_owned()
        }
        DuplicateFailure::Unreadable => ambre_chrome::commands::tr!(
            "The document was not copied: this device could not read it whole."
        )
        .to_owned(),
    }
}

/// The name of the copy of a document named `name`, in the language of the
/// reader (`CHROME-665`). It keeps to the budget of a name: a long one is cut
/// and ends on an ellipsis.
pub(crate) fn copy_name(name: Option<&Validated<Name>>) -> Validated<Name> {
    let words = match name.map(|n| n.as_str().trim()).filter(|n| !n.is_empty()) {
        Some(name) => ambre_chrome::commands::trf!("Copy of {}", name),
        None => ambre_chrome::commands::tr!(ctxt = "a copied document", "Copy").to_owned(),
    };
    Validated::parse(words.as_str()).unwrap_or_else(|_| {
        let mut cut: String = words.chars().take(ambre_core::NAME_MAX_CHARS - 1).collect();
        cut.push('\u{2026}');
        Validated::parse(cut).unwrap_or_default()
    })
}

/// When `doc` was deleted: `Today`, or the day and the month.
pub(crate) fn deleted_on(doc: &DocumentSummary, now: Instant<UnixMs>) -> String {
    let Some(stay) = doc.trashed else {
        return String::new();
    };
    let on = Date::of(stay.at);
    if on == Date::of(Instant::<Relayed>::new(now.get())) {
        ambre_chrome::commands::tr!("Today").to_owned()
    } else {
        on.short()
    }
}

/// The time `doc` has left, `Erased in 19 days`, and whether it is short.
pub(crate) fn time_left(doc: &DocumentSummary, now: Instant<UnixMs>) -> (String, Urgency) {
    let Some(at) = doc.expires_at else {
        return (String::new(), Urgency::Later);
    };
    let urgency = if limits::expiry(at, now).is_soon() {
        Urgency::Soon
    } else {
        Urgency::Later
    };
    (
        limits::days_left(limits::days_until(at, now), DaysWords::Erased),
        urgency,
    )
}

/// Whether the erasure falls inside the warning window of an expiry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Urgency {
    Soon,
    Later,
}

/// The lead of the place: how long a document waits, and the space it holds.
pub(crate) fn lead(trash: &Trash) -> String {
    let days = delay_days().get();
    match trash.stored().filter(|_| !trash.docs().is_empty()) {
        Some(stored) => ambre_chrome::commands::trf!(
            "A deleted document waits {} days, then the server erases it. Until then it counts in your storage: {}.",
            days,
            limits::size(stored)
        ),
        None => ambre_chrome::commands::trf!(
            "A deleted document waits {} days, then the server erases it.",
            days
        ),
    }
}

/// The count of the documents in the trash, `4 documents`.
pub(crate) fn counted(trash: &Trash) -> String {
    ambre_chrome::commands::trn!("{count} document", "{count} documents", trash.docs().len())
}

/// What the confirmation of an empty trash says.
pub(crate) fn empty_words(trash: &Trash) -> String {
    let what = match trash.stored() {
        Some(stored) => [&counted(trash), " (", &limits::size(stored), ")"].concat(),
        None => counted(trash),
    };
    ambre_chrome::commands::trf!(
        "The server erases {}, with the pictures and the history. Nobody can restore them.",
        what
    )
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "trash_tests.rs"]
mod tests;
