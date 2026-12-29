//! The state the header shows for the routed document: whether it is
//! still loading, and whether its link is up (`-chrome.md` 2.G).

/// How far the open of the routed document went.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Hydration {
    /// No document waits: its page shows it, or none is open.
    #[default]
    Idle,
    /// The document opened, and its first snapshot has not landed yet.
    Hydrating,
    /// Its content landed, and its view has not shown it yet (`CHROME-673`).
    Settling,
}

/// Header status + loading state, derived from two independent signals carried
/// in one value so the relay updates each field where it learns it.
///
/// - `hydrating`: `Hydrating` from opening a document until its initial snapshot lands
///   (`UiEvent::DocumentReady`). Drives the canvas loading overlay and the
///   transient "Syncing" label. An empty/brand-new document never produces a
///   snapshot, so this is cleared by the explicit ready event, not by content.
/// - `connected`: mirrors the document's WebSocket link
///   (`UiEvent::ConnectionStatus`). Drives the "Synced" vs "Offline" label.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) struct ChromeStatus {
    pub(super) hydrating: Hydration,
    pub(super) connected: ambre_core::LinkState,
    /// Whether the storage cap holds a change of the open document
    /// (`CHROME-482`).
    pub(super) held: CapHold,
    /// What the relay said of the open document: in the trash, or erased.
    /// `None` while it opens and writes as usual (`CHROME-662`).
    pub(super) gone: Option<ambre_bus::TrashState>,
    /// Whether the edits of the open document, and of those shown inside it,
    /// reach the relay (`CHROME-757`).
    pub(super) saves: Saves,
    /// Why the page shows nothing of the open document (`CHROME-756`,
    /// `CHROME-763`).
    pub(super) refused: Option<Refused>,
}

/// Why the page shows a card in place of the open document.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Refused {
    /// This build does not read it.
    Schema(ambre_core::SchemaRefusal),
    /// No device of the user followed its invite link, and an open may still
    /// succeed (`SYNC-427`).
    NeedsLink,
}

impl Refused {
    /// The card that stays once the document opened: one that asked for the
    /// link has it.
    pub(super) fn once_open(self) -> Option<Self> {
        match self {
            Self::Schema(_) => Some(self),
            Self::NeedsLink => None,
        }
    }
}

/// What the page of the open document shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shows {
    /// The document, or its loading screen.
    Document,
    /// A card in its place: nothing on the page reads or edits it.
    Card,
}

/// Whether the edits of the user reach the relay, the state that asks the most
/// of them last (`CHROME-757`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub(super) enum Saves {
    /// They leave, or wait on the link or on the storage cap.
    #[default]
    Kept,
    /// The relay fails to take them, and the worker sends them again.
    Retries,
    /// The relay refused one from a user who can only read by now. Nothing of
    /// what waits here will leave.
    Barred,
    /// The relay refused one from a writer: the page takes no more, and a
    /// reload sends what waits.
    Stopped,
}

impl Saves {
    /// What `sending` means to a user of `role`.
    pub(super) fn of(sending: ambre_bus::Sending, role: ambre_core::Role) -> Self {
        match sending {
            ambre_bus::Sending::Flows => Self::Kept,
            ambre_bus::Sending::Retries => Self::Retries,
            ambre_bus::Sending::Stopped if role.can_write_document() => Self::Stopped,
            ambre_bus::Sending::Stopped => Self::Barred,
        }
    }
}

/// Whether the storage cap holds a change of the open document.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum CapHold {
    /// Every change left, or waits on the link alone.
    #[default]
    Clear,
    /// The relay refused a change on the cap of the user, and the change
    /// waits on this device until the cap has room (`SYNC-338`).
    Mine,
    /// The relay refused a change on the cap of another owner of the
    /// document.
    Owner,
}

impl CapHold {
    /// Whose cap holds the change of `document`, read from its listed owner.
    pub(super) fn of(
        owner: Option<ambre_core::id::Id<ambre_core::id::User>>,
        me: Option<ambre_core::id::Id<ambre_core::id::User>>,
    ) -> Self {
        match (owner, me) {
            (Some(owner), Some(me)) if owner != me => Self::Owner,
            _ => Self::Mine,
        }
    }

    /// The words of the toast that says once that the cap refused a change
    /// (`CHROME-483`), with the cap when the user's own is full.
    pub(super) fn toast(self, cap: Option<ambre_bus::StorageUse>) -> String {
        match (self, cap) {
            (Self::Mine, Some(space)) => [
                ambre_chrome::commands::tr!("Storage full: your account uses "),
                &super::limits::used_line(ambre_bus::StorageUse { stored: space.cap, ..space }),
                ambre_chrome::commands::tr!(
                    ". Your change stays on this device until space is freed."
                ),
            ]
            .concat(),
            (Self::Owner, _) => ambre_chrome::commands::tr!(
                "Storage full: the owner of this document has no space left. Your change stays on this device until they free space."
            )
            .to_owned(),
            _ => ambre_chrome::commands::tr!(
                "Storage full: your change stays on this device until space is freed."
            )
            .to_owned(),
        }
    }
}

impl ChromeStatus {
    pub(super) fn shows(self) -> Shows {
        if self.gone.is_some() || self.refused.is_some() {
            Shows::Card
        } else {
            Shows::Document
        }
    }

    #[cfg(target_arch = "wasm32")]
    /// Localized header label for the current state (`-chrome.md` 2.G). While the
    /// document is hydrating the link state is irrelevant -- the user reads it as
    /// "still loading".
    pub(super) fn label(self) -> &'static str {
        if self.gone == Some(ambre_bus::TrashState::InTrash) {
            return ambre_chrome::commands::tr!("In the trash");
        }
        match (self.hydrating, self.connected) {
            (Hydration::Hydrating | Hydration::Settling, _) => {
                ambre_chrome::commands::tr!("Syncing")
            }
            (Hydration::Idle, ambre_core::LinkState::Connected) => {
                ambre_chrome::commands::tr!("Synced")
            }
            (Hydration::Idle, ambre_core::LinkState::Disconnected) => {
                ambre_chrome::commands::tr!("Offline")
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    /// CSS modifier for the status dot colour (paired with `.dot` in styles.css).
    pub(super) fn dot_class(self) -> &'static str {
        if self.shows() == Shows::Card {
            return "dot offline";
        }
        match (self.hydrating, self.connected) {
            (Hydration::Hydrating | Hydration::Settling, _) => "dot syncing",
            (Hydration::Idle, ambre_core::LinkState::Connected) => "dot",
            (Hydration::Idle, ambre_core::LinkState::Disconnected) => "dot offline",
        }
    }

    /// Whether the loading screen covers the page (`CHROME-672`). The address
    /// names `routed` before the engine is `bound` to it, so the screen reads
    /// both. No frame shows the document that leaves under the new address.
    pub(super) fn loads(
        self,
        routed: Option<ambre_core::id::Id<ambre_core::id::Document>>,
        bound: Option<ambre_core::id::Id<ambre_core::id::Document>>,
    ) -> bool {
        self.hydrating != Hydration::Idle || (routed.is_some() && routed != bound)
    }

    /// A failed open of the active document lowers its loading screen, and
    /// answers the notice to raise (`CHROME-104`). A failure of a document
    /// already left changes nothing.
    pub(super) fn open_failed(
        &mut self,
        current: Option<ambre_core::id::Id<ambre_core::id::Document>>,
        failed: ambre_core::id::Id<ambre_core::id::Document>,
    ) -> Option<&'static str> {
        if current != Some(failed) {
            return None;
        }
        self.hydrating = Hydration::Idle;
        Some(ambre_chrome::commands::tr!("The document could not open."))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "chrome_status_tests.rs"]
mod tests;
