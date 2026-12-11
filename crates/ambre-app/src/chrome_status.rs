//! The state the header shows for the routed document: whether it is
//! still loading, and whether its link is up (`-chrome.md` 2.G).

ambre_core::define_flag! {
    /// Whether the routed document waits for its first snapshot.
    pub(super) enum Hydration {
        /// No document waits: its first snapshot landed, or none is open.
        Idle,
        /// The document opened, and its first snapshot has not landed yet.
        Hydrating,
    }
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
                ambre_chrome::commands::tr!("Storage full: your account uses ", "Stockage plein\u{a0}: votre compte utilise "),
                &super::limits::used_line(ambre_bus::StorageUse { stored: space.cap, ..space }),
                ambre_chrome::commands::tr!(
                    ". Your change stays on this device until space is freed.",
                    ". Votre modification reste sur cet appareil jusqu'\u{e0} ce que de l'espace soit lib\u{e9}r\u{e9}."
                ),
            ]
            .concat(),
            (Self::Owner, _) => ambre_chrome::commands::tr!(
                "Storage full: the owner of this document has no space left. Your change stays on this device until they free space.",
                "Stockage plein\u{a0}: le propri\u{e9}taire de ce document n'a plus d'espace. Votre modification reste sur cet appareil jusqu'\u{e0} ce qu'il lib\u{e8}re de l'espace."
            )
            .to_owned(),
            _ => ambre_chrome::commands::tr!(
                "Storage full: your change stays on this device until space is freed.",
                "Stockage plein\u{a0}: votre modification reste sur cet appareil jusqu'\u{e0} ce que de l'espace soit lib\u{e9}r\u{e9}."
            )
            .to_owned(),
        }
    }
}

impl ChromeStatus {
    #[cfg(target_arch = "wasm32")]
    /// Localized header label for the current state (`-chrome.md` 2.G). While the
    /// document is hydrating the link state is irrelevant -- the user reads it as
    /// "still loading".
    pub(super) fn label(self) -> &'static str {
        match (self.hydrating, self.connected) {
            (Hydration::Hydrating, _) => ambre_chrome::commands::tr!("Syncing", "Synchronisation"),
            (Hydration::Idle, ambre_core::LinkState::Connected) => {
                ambre_chrome::commands::tr!("Synced", "Synchronis\u{e9}")
            }
            (Hydration::Idle, ambre_core::LinkState::Disconnected) => {
                ambre_chrome::commands::tr!("Offline", "Hors ligne")
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    /// CSS modifier for the status dot colour (paired with `.dot` in styles.css).
    pub(super) fn dot_class(self) -> &'static str {
        match (self.hydrating, self.connected) {
            (Hydration::Hydrating, _) => "dot syncing",
            (Hydration::Idle, ambre_core::LinkState::Connected) => "dot",
            (Hydration::Idle, ambre_core::LinkState::Disconnected) => "dot offline",
        }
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
        Some(ambre_chrome::commands::tr!(
            "The document could not open.",
            "Le document n'a pas pu s'ouvrir."
        ))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "chrome_status_tests.rs"]
mod tests;
